//! Dock Folder Stacks editor card: reorder, remove, per-folder sort/order/display/view
//! pickers, manual path entry, and folder chooser dialog.

use gpui::{
    AnyElement, Context, Div, IntoElement, ParentElement, SharedString, Styled, Window, div,
    prelude::*, px,
};

use super::SettingsView;
use super::controls::{ButtonTone, button, card, group_heading, icon_button, segmented};
use super::dock::{DISPLAY_OPTS, ORDER_OPTS, VIEW_OPTS};
use super::dock_path::stack_display_name;
use super::dropdown::{DropdownId, DropdownOption};
use crate::gsettings::FolderStack;

const SORT_OPTS: &[DropdownOption] = &[
    DropdownOption {
        value: "name",
        label: "Name",
    },
    DropdownOption {
        value: "date-modified",
        label: "Date Modified",
    },
    DropdownOption {
        value: "date-created",
        label: "Date Created",
    },
    DropdownOption {
        value: "kind",
        label: "Kind",
    },
];

impl SettingsView {
    pub(super) fn render_folder_stacks_card(
        &self,
        hoverable: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let palette = self.palette();
        let total = self.settings.dock_stacks.len();
        let mut rows: Vec<AnyElement> = self
            .settings
            .dock_stacks
            .iter()
            .enumerate()
            .map(|(idx, stack)| self.render_stack_row(idx, total, stack, hoverable, window, cx))
            .collect();

        if rows.is_empty() {
            rows.push(
                div()
                    .px(px(14.0))
                    .py(px(12.0))
                    .text_size(px(12.5))
                    .text_color(palette.muted_fg)
                    .child("No folder stacks configured. Add a folder path or xdg:download below.")
                    .into_any_element(),
            );
        }

        let add_row = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .px(px(14.0))
            .py(px(10.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(self.folder_input.clone())
                    .child(
                        button(
                            "stack-pick-folder",
                            "Pick Folder…",
                            ButtonTone::Normal,
                            &palette,
                            hoverable,
                        )
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.pick_folder_dialog(cx);
                        })),
                    )
                    .child(
                        button("stack-add", "Add", ButtonTone::Accent, &palette, hoverable)
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.add_folder_stack_from_input(cx);
                            })),
                    ),
            )
            .children(self.folder_error.as_ref().map(|msg| {
                div()
                    .text_size(px(11.5))
                    .text_color(palette.destructive_fg)
                    .child(msg.clone())
            }));
        rows.push(add_row.into_any_element());

        div()
            .flex()
            .flex_col()
            .child(group_heading(
                "Folder Stacks",
                Some("Folders shown in the dock between the separator and Trash"),
                &palette,
            ))
            .child(card(rows, &palette))
    }

    fn render_stack_row(
        &self,
        idx: usize,
        total: usize,
        stack: &FolderStack,
        hoverable: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = self.palette();
        let (title, subtitle) = stack_display_name(&stack.path);
        let can_up = idx > 0;
        let can_down = idx + 1 < total;

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .flex_1()
                    .child(
                        div()
                            .text_size(px(13.5))
                            .text_color(palette.window_fg)
                            .truncate()
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(palette.muted_fg)
                            .truncate()
                            .child(subtitle),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(4.0))
                    .child(
                        icon_button(
                            SharedString::from(format!("stack-up-{idx}")),
                            "↑",
                            !can_up,
                            false,
                            &palette,
                            hoverable,
                        )
                        .when(can_up, |el| {
                            el.on_click(cx.listener(move |view, _, _, cx| {
                                view.move_stack(idx, idx - 1, cx);
                            }))
                        }),
                    )
                    .child(
                        icon_button(
                            SharedString::from(format!("stack-down-{idx}")),
                            "↓",
                            !can_down,
                            false,
                            &palette,
                            hoverable,
                        )
                        .when(can_down, |el| {
                            el.on_click(cx.listener(move |view, _, _, cx| {
                                view.move_stack(idx, idx + 1, cx);
                            }))
                        }),
                    )
                    .child(
                        icon_button(
                            SharedString::from(format!("stack-rm-{idx}")),
                            "×",
                            false,
                            true,
                            &palette,
                            hoverable,
                        )
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.remove_stack(idx, cx);
                        })),
                    ),
            );

        let pickers = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .child(self.render_dropdown(
                DropdownId::StackSort(idx),
                SORT_OPTS,
                &stack.sort,
                move |view, value, cx| {
                    view.update_stack(idx, |st| st.sort = value.to_owned(), cx);
                },
                window,
                cx,
            ))
            .child(segmented(
                format!("stack-order-{idx}"),
                ORDER_OPTS,
                &stack.order,
                &palette,
                hoverable,
                cx.listener(move |view, value: &&'static str, _, cx| {
                    let v = (*value).to_owned();
                    view.update_stack(idx, |st| st.order = v, cx);
                }),
            ))
            .child(segmented(
                format!("stack-display-{idx}"),
                DISPLAY_OPTS,
                &stack.display,
                &palette,
                hoverable,
                cx.listener(move |view, value: &&'static str, _, cx| {
                    let v = (*value).to_owned();
                    view.update_stack(idx, |st| st.display = v, cx);
                }),
            ))
            .child(segmented(
                format!("stack-view-{idx}"),
                VIEW_OPTS,
                &stack.view,
                &palette,
                hoverable,
                cx.listener(move |view, value: &&'static str, _, cx| {
                    let v = (*value).to_owned();
                    view.update_stack(idx, |st| st.view = v, cx);
                }),
            ));

        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .px(px(14.0))
            .py(px(12.0))
            .child(header)
            .child(pickers)
            .into_any_element()
    }

    pub(super) fn move_stack(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        if from < self.settings.dock_stacks.len() && to < self.settings.dock_stacks.len() {
            self.settings.dock_stacks.swap(from, to);
            let stacks = self.settings.dock_stacks.clone();
            self.write_gsetting(move |store| store.set_stacks(&stacks));
            cx.notify();
        }
    }

    pub(super) fn remove_stack(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx < self.settings.dock_stacks.len() {
            self.settings.dock_stacks.remove(idx);
            self.open_dropdown = None;
            let stacks = self.settings.dock_stacks.clone();
            self.write_gsetting(move |store| store.set_stacks(&stacks));
            cx.notify();
        }
    }

    pub(super) fn update_stack(
        &mut self,
        idx: usize,
        f: impl FnOnce(&mut FolderStack),
        cx: &mut Context<Self>,
    ) {
        if let Some(stack) = self.settings.dock_stacks.get_mut(idx) {
            f(stack);
            let stacks = self.settings.dock_stacks.clone();
            self.write_gsetting(move |store| store.set_stacks(&stacks));
            cx.notify();
        }
    }
}
