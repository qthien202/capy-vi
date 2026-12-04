//! Trạng thái toàn app: danh sách khoản chi (bản sao trong bộ nhớ của IndexedDB),
//! ngân sách ngày và tình trạng đồng bộ.

use capy_core::Expense;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::{db, prefs, sync};

#[derive(Clone, Debug, PartialEq)]
pub enum SyncStatus {
    Idle,
    Syncing,
    Synced(i64),
    Offline,
    SignedOut,
    Failed(String),
}

#[derive(Clone, Copy)]
pub struct AppState {
    pub expenses: RwSignal<Vec<Expense>>,
    pub budget: RwSignal<i64>,
    pub sync: RwSignal<SyncStatus>,
}

impl AppState {
    pub fn provide() {
        let state = AppState {
            expenses: RwSignal::new(Vec::new()),
            budget: RwSignal::new(prefs::daily_budget()),
            sync: RwSignal::new(SyncStatus::Idle),
        };
        provide_context(state);
        spawn_local(async move {
            if let Ok(all) = db::all_expenses().await {
                state.expenses.set(all);
            }
            sync::trigger(state);
        });
    }

    pub fn get() -> Self {
        expect_context()
    }

    /// Cập nhật bản sao trong bộ nhớ (đã ghi IndexedDB ở nơi gọi).
    pub fn put_local(&self, e: Expense) {
        self.expenses.update(|v| match v.iter_mut().find(|x| x.id == e.id) {
            Some(slot) => *slot = e,
            None => v.push(e),
        });
    }

    /// Người dùng thêm/sửa/xóa: ghi máy trước, rồi đồng bộ nền.
    pub async fn save(&self, e: Expense) -> db::Res<()> {
        db::save_expense(&e, true).await?;
        self.put_local(e);
        sync::trigger(*self);
        Ok(())
    }
}
