use gpui::{
    Bounds, Context, Entity, MouseButton, Pixels, Point, Render, SharedString, Size,
    UniformListScrollHandle, Window, WindowBounds, WindowOptions, div, prelude::*, px, size,
};
use velorra::{
    Badge, Button, Checkbox, ConfirmDialog, ContextMenu, EmptyState, IconName, Kbd, KitAssets,
    MenuItem, Palette, Popover, ProgressBar, RadioGroup, RadioOption, Root, Select, SelectOption,
    SelectState, Sheet, Sidebar, SidebarItem, SidebarSection, Skeleton, Slider, Spinner, Switch,
    TabItem, Tabs, TextArea, TextInput, ThemeMode, Toast, Tooltip, active_palette, section_card,
    section_heading, set_palette, setting_row, virtual_list, window_options,
};
#[cfg(feature = "debug-bridge")]
use velorra::{DebugHooks, attach_debug_bridge, is_background_launch, window_size_from_env};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Section {
    Controls,
    Inputs,
    Overlays,
    Data,
}

struct GalleryApp {
    section: Section,
    theme_mode: ThemeMode,
    accent_hex: &'static str,
    tab_choice: &'static str,
    switch_a: bool,
    checkbox_a: bool,
    checkbox_indeterminate: bool,
    radio_value: SharedString,
    slider_volume: f64,
    slider_speed: f64,
    popover_open: bool,
    context_menu_pos: Option<Point<Pixels>>,
    search_input: Entity<TextInput>,
    password_input: Entity<TextInput>,
    notes: Entity<TextArea>,
    select_quality: Entity<SelectState<&'static str>>,
    select_country: Entity<SelectState<&'static str>>,
    virtual_scroll: UniformListScrollHandle,
}

impl GalleryApp {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let accent_hex = "#E5A00D";
        set_palette(cx, Palette::for_window(ThemeMode::Dark, accent_hex, window));

        let search_input = cx.new(|cx| {
            TextInput::new("Search components (try Cmd+A, Option+Arrows, Cmd+Z)...", cx)
                .with_icon(IconName::Search.path())
                .with_value("Velorra")
                .clearable(true)
        });
        let password_input = cx.new(|cx| {
            TextInput::new("Enter API token...", cx)
                .password()
                .with_value("plex-token-1234")
        });
        let notes = cx.new(|cx| {
            TextArea::new("Write a multiline note…", cx)
                .with_value("Multiline editing\nTry selection, undo, or native IME input.")
                .monospace(true)
                .line_numbers(true)
                .tab_size(2)
                .auto_indent(true)
        });
        let select_quality = cx.new(|cx| {
            SelectState::new(
                vec![
                    SelectOption::new("Original (4K HDR)", "orig").icon(IconName::Sparkles),
                    SelectOption::new("1080p High (12 Mbps)", "1080p").icon(IconName::Film),
                    SelectOption::new("720p Balanced (4 Mbps)", "720p").icon(IconName::Tv),
                    SelectOption::new("Offline Cache Only", "offline").disabled(true),
                ],
                cx,
            )
            .with_selected_value(&"orig")
        });
        let select_country = cx.new(|cx| {
            SelectState::new(
                vec![
                    SelectOption::new("Germany", "de").description("CET / Europe"),
                    SelectOption::new("United States", "us").description("North America"),
                    SelectOption::new("Japan", "jp").description("JST / Asia"),
                    SelectOption::new("United Kingdom", "uk").description("GMT / Europe"),
                    SelectOption::new("Canada", "ca").description("North America"),
                    SelectOption::new("Switzerland", "ch").description("CET / Europe"),
                ],
                cx,
            )
            .with_selected_value(&"de")
            .searchable(true, cx)
        });

        Self {
            section: Section::Controls,
            theme_mode: ThemeMode::Dark,
            accent_hex,
            tab_choice: "overview",
            switch_a: true,
            checkbox_a: true,
            checkbox_indeterminate: true,
            radio_value: SharedString::from("hardware"),
            slider_volume: 72.0,
            slider_speed: 1.25,
            popover_open: false,
            context_menu_pos: None,
            search_input,
            password_input,
            notes,
            select_quality,
            select_country,
            virtual_scroll: UniformListScrollHandle::new(),
        }
    }

    fn apply_theme(&mut self, mode: ThemeMode, window: &Window, cx: &mut Context<Self>) {
        self.theme_mode = mode;
        set_palette(cx, Palette::for_window(mode, self.accent_hex, window));
        cx.notify();
    }

    fn render_controls(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let this_sw = this.clone();
        let this_cb = this.clone();
        let this_rg = this.clone();
        let this_tab = this.clone();
        let this_vol = this.clone();
        let this_spd = this.clone();

        div()
            .flex()
            .flex_col()
            .gap(px(22.0))
            .child(section_heading("Buttons, Badges & Tabs", p))
            .child(
                div()
                    .p(px(18.0))
                    .rounded(px(12.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                Button::new("btn-primary")
                                    .primary()
                                    .icon(IconName::Play)
                                    .label("Play Now")
                                    .tooltip("Start playback immediately")
                                    .on_click(|_, _, cx| {
                                        Root::push_toast(
                                            Toast::success("Playback started"),
                                            cx,
                                        );
                                    }),
                            )
                            .child(
                                Button::new("btn-secondary")
                                    .secondary()
                                    .icon(IconName::Bookmark)
                                    .label("Watchlist"),
                            )
                            .child(
                                Button::new("btn-outline")
                                    .outline()
                                    .icon(IconName::Sliders)
                                    .label("Configure"),
                            )
                            .child(
                                Button::new("btn-ghost")
                                    .ghost()
                                    .icon(IconName::Copy)
                                    .label("Copy Link"),
                            )
                            .child(
                                Button::new("btn-danger")
                                    .danger()
                                    .icon(IconName::Trash)
                                    .label("Delete"),
                            )
                            .child(
                                Button::new("btn-loading")
                                    .secondary()
                                    .loading(true)
                                    .label("Syncing"),
                            )
                            .child(
                                Button::icon_only("btn-icon-only", IconName::Settings)
                                    .tooltip("Open preferences"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.0))
                            .child(Badge::new("4K HDR").primary().icon(IconName::Sparkles))
                            .child(Badge::new("Direct Play").success())
                            .child(Badge::new("Transcoding").warning())
                            .child(Badge::new("Offline").danger())
                            .child(Badge::new("Dolby Atmos").info())
                            .child(Kbd::new("⌘K"))
                            .child(Kbd::new("⇧⌘P"))
                            .child(Spinner::new().size(16.0)),
                    )
                    .child(
                        Tabs::new("gallery-tabs", self.tab_choice)
                            .segmented()
                            .items([
                                TabItem::new("overview", "Overview").icon(IconName::Home),
                                TabItem::new("audio", "Audio").icon(IconName::AudioLines).badge("3"),
                                TabItem::new("subtitles", "Subtitles").icon(IconName::Subtitles),
                            ])
                            .on_change(move |k, _, cx| {
                                let key = *k;
                                let _ = this_tab.update(cx, |app, cx| {
                                    app.tab_choice = key;
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .child(section_heading("Switches, Checkboxes, Radio & Sliders", p))
            .child(section_card(
                p,
                vec![
                    setting_row(
                        "Hardware Decoding",
                        "Use Apple VideoToolbox for 4K HEVC & AV1 streams.",
                        Switch::new("sw-hw")
                            .checked(self.switch_a)
                            .on_change(move |v, _, cx| {
                                let _ = this_sw.update(cx, |app, cx| {
                                    app.switch_a = v;
                                    cx.notify();
                                });
                            })
                            .into_any_element(),
                        p,
                    ),
                    setting_row(
                        "Playback Checkboxes",
                        "Supports checked, unchecked, and indeterminate states.",
                        div()
                            .flex()
                            .items_center()
                            .gap(px(16.0))
                            .child(
                                Checkbox::new("cb-sub")
                                    .checked(self.checkbox_a)
                                    .label("Auto Subtitles")
                                    .on_change(move |v, _, cx| {
                                        let _ = this_cb.update(cx, |app, cx| {
                                            app.checkbox_a = v;
                                            cx.notify();
                                        });
                                    }),
                            )
                            .child(
                                Checkbox::new("cb-indet")
                                    .indeterminate(self.checkbox_indeterminate)
                                    .label("Partial Sync"),
                            )
                            .into_any_element(),
                        p,
                    ),
                    setting_row(
                        "Decoder Mode",
                        "Single-choice radio group with descriptions.",
                        RadioGroup::new("rg-decoder", self.radio_value.clone())
                            .horizontal()
                            .options([
                                RadioOption::new("hardware", "Hardware"),
                                RadioOption::new("software", "Software"),
                                RadioOption::new("auto", "Auto"),
                            ])
                            .on_change(move |val, _, cx| {
                                let next = SharedString::from(val.to_string());
                                let _ = this_rg.update(cx, |app, cx| {
                                    app.radio_value = next;
                                    cx.notify();
                                });
                            })
                            .into_any_element(),
                        p,
                    ),
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(14.0))
                        .child(
                            Slider::new("sl-vol", self.slider_volume, 0.0, 100.0)
                                .step(1.0)
                                .label("Master Volume")
                                .value_label(format!("{:.0}%", self.slider_volume))
                                .on_change(move |v, _, cx| {
                                    let _ = this_vol.update(cx, |app, cx| {
                                        app.slider_volume = v;
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(
                            Slider::new("sl-spd", self.slider_speed, 0.5, 2.5)
                                .step(0.25)
                                .label("Playback Speed")
                                .value_label(format!("{:.2}×", self.slider_speed))
                                .on_change(move |v, _, cx| {
                                    let _ = this_spd.update(cx, |app, cx| {
                                        app.slider_speed = v;
                                        cx.notify();
                                    });
                                }),
                        )
                        .into_any_element(),
                ],
            ))
    }

    fn render_inputs(&self, p: Palette) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(section_heading("TextInput (IME, Selection, Undo/Redo) & Stateful Select", p))
            .child(
                div()
                    .p(px(18.0))
                    .rounded(px(12.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(self.search_input.clone())
                    .child(self.password_input.clone())
                    .child(div().h(px(180.)).child(self.notes.clone()))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(14.0))
                            .child(
                                Select::new("quality-select", &self.select_quality)
                                    .width(230.0),
                            )
                            .child(
                                Select::new("country-combobox", &self.select_country)
                                    .width(230.0)
                                    .placeholder("Search region..."),
                            ),
                    ),
            )
    }

    fn render_overlays(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let this_pop = this.clone();
        let this_pop_dismiss = this.clone();
        let this_ctx = this.clone();

        div()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(section_heading("Root Overlays: Dialogs, Sheets, Toasts, Popover & ContextMenu", p))
            .child(
                div()
                    .p(px(18.0))
                    .rounded(px(12.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        Button::new("open-confirm")
                            .danger()
                            .icon(IconName::Trash)
                            .label("Confirm Dialog")
                            .on_click(|_, _, cx| {
                                Root::open_confirm(
                                    ConfirmDialog::new(
                                        "Clear Image Cache?",
                                        "Cached thumbnails will be re-downloaded automatically on demand.",
                                    )
                                    .destructive()
                                    .confirm_label("Clear Cache")
                                    .on_confirm(|_, cx| {
                                        Root::push_toast(Toast::success("Image cache cleared"), cx);
                                    }),
                                    cx,
                                );
                            }),
                    )
                    .child(
                        Button::new("open-sheet")
                            .secondary()
                            .icon(IconName::PanelLeft)
                            .label("Open Sheet")
                            .on_click(|_, _, cx| {
                                Root::open_sheet(
                                    Sheet::new("Stream Inspector", |_, cx| {
                                        let p = active_palette(cx);
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(12.0))
                                            .child(
                                                div()
                                                    .text_size(px(13.0))
                                                    .text_color(p.text_muted)
                                                    .child("Press Escape or click outside to close this slide-over drawer."),
                                            )
                                            .child(ProgressBar::new(0.82).label("Buffer health"))
                                            .into_any_element()
                                    }),
                                    cx,
                                );
                            }),
                    )
                    .child(
                        Button::new("push-toasts")
                            .primary()
                            .icon(IconName::Sparkles)
                            .label("Stack Toasts")
                            .on_click(|_, _, cx| {
                                Root::push_toast(Toast::info("Connected to Plex server"), cx);
                                Root::push_toast(Toast::warning("Subtitle font fallback used"), cx);
                                Root::push_toast(Toast::error("Transcoder session interrupted"), cx);
                            }),
                    )
                    .child(
                        div()
                            .relative()
                            .child(
                                Button::new("toggle-popover")
                                    .outline()
                                    .label("Popover")
                                    .on_click(move |_, _, cx| {
                                        let _ = this_pop.update(cx, |app, cx| {
                                            app.popover_open = !app.popover_open;
                                            cx.notify();
                                        });
                                    }),
                            )
                            .when(self.popover_open, |el| {
                                el.child(
                                    Popover::new(
                                        "demo-popover",
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(6.0))
                                            .child(
                                                div()
                                                    .text_size(px(13.0))
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(p.text)
                                                    .child("Quick Info"),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.0))
                                                    .text_color(p.text_muted)
                                                    .child("Anchored popovers dismiss on click-outside."),
                                            ),
                                    )
                                    .width(230.0)
                                    .offset(0.0, 40.0)
                                    .on_dismiss(move |_, cx| {
                                        let _ = this_pop_dismiss.update(cx, |app, cx| {
                                            app.popover_open = false;
                                            cx.notify();
                                        });
                                    }),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .id("context-menu-zone")
                    .w_full()
                    .h(px(96.0))
                    .rounded(px(12.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border_strong)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.0))
                    .text_color(p.text_muted)
                    .tooltip(Tooltip::with_shortcut("Right-click anywhere in this box", "⌃Click"))
                    .on_mouse_down(MouseButton::Right, move |ev, _, cx| {
                        let pos = ev.position;
                        let _ = this_ctx.update(cx, |app, cx| {
                            app.context_menu_pos = Some(pos);
                            cx.notify();
                        });
                    })
                    .child("Right-click here to open ContextMenu"),
            )
    }

    fn render_data(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(section_heading("Feedback, Skeletons & Virtualized List (10,000 rows)", p))
            .child(
                div()
                    .p(px(18.0))
                    .rounded(px(12.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(ProgressBar::new(0.68).label("Library Metadata Scan"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(Skeleton::new(36.0).circle(36.0))
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.0))
                                    .child(Skeleton::new(12.0).width(180.0))
                                    .child(Skeleton::new(10.0).width(260.0)),
                            ),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .h(px(180.0))
                    .rounded(px(12.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border)
                    .overflow_hidden()
                    .child(virtual_list(
                        "gallery-vlist",
                        10_000,
                        &self.virtual_scroll,
                        cx,
                        |_this, range, _, cx| {
                            let p = active_palette(cx);
                            range
                                .map(|i| {
                                    div()
                                        .w_full()
                                        .h(px(34.0))
                                        .px(px(14.0))
                                        .border_b_1()
                                        .border_color(p.border)
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .text_size(px(12.5))
                                        .child(
                                            div()
                                                .text_color(p.text)
                                                .child(format!("Media Item #{:05}", i + 1)),
                                        )
                                        .child(Badge::new("4K").neutral_or_primary(i % 3 == 0))
                                })
                                .collect()
                        },
                    )),
            )
            .child(
                EmptyState::new("No downloads queued")
                    .icon(IconName::Download)
                    .description("Items you pin for offline viewing will appear here.")
                    .action(Button::new("empty-cta").primary().label("Browse Library")),
            )
    }
}

trait BadgeExt {
    fn neutral_or_primary(self, primary: bool) -> Self;
}

impl BadgeExt for Badge {
    fn neutral_or_primary(self, primary: bool) -> Self {
        if primary { self.primary() } else { self }
    }
}

impl Render for GalleryApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = active_palette(cx);
        let this = cx.entity().downgrade();

        let theme_btn = |mode: ThemeMode, label: &'static str| {
            let this = this.clone();
            Button::new(SharedString::from(format!("theme-{label}")))
                .small()
                .variant(if self.theme_mode == mode {
                    velorra::ButtonVariant::Primary
                } else {
                    velorra::ButtonVariant::Secondary
                })
                .label(label)
                .on_click(move |_, window, cx| {
                    let _ = this.update(cx, |app, cx| app.apply_theme(mode, window, cx));
                })
        };

        let nav_item = |sec: Section, label: &'static str, icon: IconName| {
            let this = this.clone();
            SidebarItem::new(SharedString::from(format!("nav-{label}")), label)
                .icon(icon)
                .active(self.section == sec)
                .on_click(move |_, cx| {
                    let _ = this.update(cx, |app, cx| {
                        app.section = sec;
                        cx.notify();
                    });
                })
        };

        let ctx_menu = self.context_menu_pos.map(|pos| {
            let this_dismiss = this.clone();
            ContextMenu::new("gallery-ctx", pos)
                .header("Actions")
                .item(
                    MenuItem::new("Play Next")
                        .icon(IconName::Play)
                        .shortcut("⌘P")
                        .on_select(|_, cx| {
                            Root::push_toast(Toast::info("Queued Play Next"), cx);
                        }),
                )
                .item(
                    MenuItem::new("Copy Link")
                        .icon(IconName::Copy)
                        .shortcut("⌘C")
                        .on_select(|_, cx| {
                            Root::push_toast(Toast::success("Link copied"), cx);
                        }),
                )
                .separator()
                .item(
                    MenuItem::new("Remove Item")
                        .icon(IconName::Trash)
                        .danger()
                        .shortcut("⌫")
                        .on_select(|_, cx| {
                            Root::push_toast(Toast::error("Removed item"), cx);
                        }),
                )
                .on_dismiss(move |_, cx| {
                    let _ = this_dismiss.update(cx, |app, cx| {
                        app.context_menu_pos = None;
                        cx.notify();
                    });
                })
        });

        div()
            .size_full()
            .flex()
            .child(
                Sidebar::new("gallery-sidebar")
                    .header(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(15.0))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(p.text)
                                    .child("Velorra Gallery"),
                            )
                            .child(Badge::new("v2").primary()),
                    )
                    .section(
                        SidebarSection::new()
                            .title("COMPONENTS")
                            .child(nav_item(Section::Controls, "Controls", IconName::Sliders))
                            .child(nav_item(Section::Inputs, "Inputs & Select", IconName::Keyboard))
                            .child(nav_item(Section::Overlays, "Overlays", IconName::Layers))
                            .child(nav_item(Section::Data, "Data & Lists", IconName::Database)),
                    )
                    .footer(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(6.0))
                            .child(theme_btn(ThemeMode::Dark, "Dark"))
                            .child(theme_btn(ThemeMode::Oled, "OLED"))
                            .child(theme_btn(ThemeMode::Light, "Light"))
                            .child(theme_btn(ThemeMode::System, "Auto")),
                    ),
            )
            .child(
                div()
                    .id("gallery-main-scroll")
                    .flex_1()
                    .h_full()
                    .overflow_y_scroll()
                    .px(px(32.0))
                    .pt(px(48.0))
                    .pb(px(36.0))
                    .child(match self.section {
                        Section::Controls => self.render_controls(p, cx).into_any_element(),
                        Section::Inputs => self.render_inputs(p).into_any_element(),
                        Section::Overlays => self.render_overlays(p, cx).into_any_element(),
                        Section::Data => self.render_data(p, cx).into_any_element(),
                    }),
            )
            .when_some(ctx_menu, |el, menu| el.child(menu))
    }
}

fn main() {
    #[cfg(feature = "debug-bridge")]
    let background = is_background_launch();
    #[cfg(not(feature = "debug-bridge"))]
    let background = false;

    gpui_platform::application().with_assets(KitAssets).run(move |cx| {
        if !background {
            cx.activate(true);
        }

        #[cfg(feature = "debug-bridge")]
        let (width, height) = window_size_from_env().unwrap_or((1040.0, 720.0));
        #[cfg(not(feature = "debug-bridge"))]
        let (width, height) = (1040.0, 720.0);

        let bounds = Bounds::centered(None, size(px(width), px(height)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(Size {
                width: px(720.0),
                height: px(480.0),
            }),
            focus: !background,
            show: true,
            ..window_options("Velorra Gallery")
        };

        let gallery_entity: std::rc::Rc<std::cell::RefCell<Option<Entity<GalleryApp>>>> =
            std::rc::Rc::new(std::cell::RefCell::new(None));
        #[cfg(feature = "debug-bridge")]
        let gallery_for_hooks = gallery_entity.clone();

        let opening = cx.open_window(options, move |window, cx| {
            let app = cx.new(|cx| GalleryApp::new(window, cx));
            *gallery_entity.borrow_mut() = Some(app.clone());
            cx.new(|cx| Root::new(app, window, cx))
        });
        cx.spawn(async move |_| { opening.await.expect("open gallery window"); }).detach();

        #[cfg(feature = "debug-bridge")]
        {
            let gallery_state = gallery_for_hooks.clone();
            attach_debug_bridge(
                cx,
                DebugHooks::<Root>::new()
                    .on_state(move |root, _window, cx| {
                        let section = gallery_state
                            .borrow()
                            .as_ref()
                            .map(|g| format!("{:?}", g.read(cx).section))
                            .unwrap_or_default();
                        let theme = gallery_state
                            .borrow()
                            .as_ref()
                            .map(|g| format!("{:?}", g.read(cx).theme_mode))
                            .unwrap_or_default();
                        serde_json::json!({
                            "section": section,
                            "theme": theme,
                            "dialogs": root.dialog_count(),
                            "toasts": root.toast_count(),
                            "sheet": root.has_sheet(),
                        })
                    })
                    .on_command(move |action, cmd, root, window, cx| {
                        let Some(gallery) = gallery_for_hooks.borrow().clone() else {
                            return Err("gallery not mounted".to_string());
                        };
                        match action {
                            "section" => {
                                let name = cmd["name"].as_str().unwrap_or("controls");
                                let target = match name {
                                    "controls" => Section::Controls,
                                    "inputs" => Section::Inputs,
                                    "overlays" => Section::Overlays,
                                    "data" => Section::Data,
                                    other => return Err(format!("unknown section: {other}")),
                                };
                                gallery.update(cx, |app, cx| {
                                    app.section = target;
                                    cx.notify();
                                });
                                Ok(serde_json::json!({ "section": format!("{target:?}") }))
                            }
                            "theme" => {
                                let mode = match cmd["mode"].as_str().unwrap_or("dark") {
                                    "dark" => ThemeMode::Dark,
                                    "oled" => ThemeMode::Oled,
                                    "light" => ThemeMode::Light,
                                    "system" => ThemeMode::System,
                                    other => return Err(format!("unknown theme: {other}")),
                                };
                                gallery.update(cx, |app, cx| app.apply_theme(mode, window, cx));
                                Ok(serde_json::json!({ "theme": format!("{mode:?}") }))
                            }
                            "confirm" => {
                                root.push_confirm(
                                    ConfirmDialog::new(
                                        "Confirm Action",
                                        "Opened via debug bridge.",
                                    )
                                    .destructive()
                                    .confirm_label("Proceed"),
                                    cx,
                                );
                                Ok(serde_json::json!({ "opened": "confirm" }))
                            }
                            "toast" => {
                                let msg =
                                    cmd["message"].as_str().unwrap_or("Hello from Velorra");
                                root.add_toast(Toast::success(msg.to_string()), cx);
                                Ok(serde_json::json!({ "toast": msg }))
                            }
                            "context_menu" => {
                                gallery.update(cx, |app, cx| {
                                    app.context_menu_pos = Some(gpui::point(px(340.0), px(220.0)));
                                    cx.notify();
                                });
                                Ok(serde_json::json!({ "opened": "context_menu" }))
                            }
                            _ => Err(format!("unknown action: {action}")),
                        }
                    }),
            );
        }
    });
}
