use gpui_kit::{Context, KeyDownEvent};

use crate::features::test_case_writer::service;
use crate::types::TestCase;
use crate::ui::components::copy_text_with_feedback;

use super::TestCaseWriterView;
use super::state::TestCaseRow;

impl TestCaseWriterView {
    pub(super) fn push_test_case(&mut self, tc: TestCase, cx: &mut Context<Self>) {
        let uid = self.next_row_uid;
        self.next_row_uid += 1;
        self.rows.push(TestCaseRow { uid, data: tc });
        cx.notify();
    }

    pub(super) fn delete_row(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get_mut(index) else {
            return;
        };
        row.data.deleted = true;
        if self.selected_row_uid == Some(row.uid) {
            self.selected_row_uid = None;
        }
        self.test_cases_modified = true;
        self.publish_feedback = None;
        cx.notify();
    }

    pub(super) fn restore_row(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get_mut(index) else {
            return;
        };
        row.data.deleted = false;
        self.selected_row_uid = Some(row.uid);
        self.test_cases_modified = true;
        self.publish_feedback = None;
        cx.notify();
    }

    pub(super) fn move_row(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        if self.is_generating {
            return;
        }
        if service::reorder_items(&mut self.rows, from, to) {
            self.selected_row_uid = Some(self.rows[to].uid);
            self.test_cases_modified = true;
            self.publish_feedback = None;
            cx.notify();
        }
    }

    pub(super) fn handle_table_key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if self.rows.is_empty() {
            return;
        }
        let key = event.keystroke.key.as_str();
        if key != "up" && key != "down" {
            return;
        }

        let mods = &event.keystroke.modifiers;
        if mods.control || mods.platform {
            return;
        }

        if mods.alt {
            if self.is_generating {
                return;
            }
            let Some(current_idx) = self
                .selected_row_uid
                .and_then(|uid| self.rows.iter().position(|r| r.uid == uid))
            else {
                return;
            };
            let target_idx = if key == "up" {
                current_idx.checked_sub(1)
            } else if current_idx + 1 < self.rows.len() {
                Some(current_idx + 1)
            } else {
                None
            };
            if let Some(to) = target_idx {
                self.move_row(current_idx, to, cx);
                cx.stop_propagation();
            }
            return;
        }

        if mods.shift {
            return;
        }

        let next_idx = match self
            .selected_row_uid
            .and_then(|uid| self.rows.iter().position(|r| r.uid == uid))
        {
            Some(current_idx) if key == "up" => {
                (0..current_idx).rev().find(|&i| !self.rows[i].data.deleted)
            }
            Some(current_idx) => {
                (current_idx + 1..self.rows.len()).find(|&i| !self.rows[i].data.deleted)
            }
            None => self.rows.iter().position(|r| !r.data.deleted),
        };

        if let Some(idx) = next_idx {
            self.selected_row_uid = Some(self.rows[idx].uid);
            cx.notify();
            cx.stop_propagation();
        }
    }

    pub(super) fn active_test_case_count(&self) -> usize {
        self.rows.iter().filter(|r| !r.data.deleted).count()
    }

    pub(super) fn markdown_table(&self) -> String {
        let items: Vec<TestCase> = self.rows.iter().map(|r| r.data.clone()).collect();
        service::convert_to_markdown_table(&items)
    }

    pub(super) fn copy_table(&mut self, cx: &mut Context<Self>) {
        let md_table = self.markdown_table();
        if md_table.is_empty() {
            return;
        }
        let mut copy_feedback = self.copy_feedback;
        copy_text_with_feedback(md_table, &mut copy_feedback, cx, |this| {
            &mut this.copy_feedback
        });
        self.copy_feedback = copy_feedback;
    }
}
