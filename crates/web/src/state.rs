//! Trạng thái toàn app: danh sách khoản chi (bản sao trong bộ nhớ của IndexedDB),
//! ngân sách ngày và tình trạng đồng bộ.

use capy_core::Expense;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::pages::FeedFilter;
use crate::{db, prefs, sync};

#[derive(Clone, Debug, PartialEq)]
pub enum SyncStatus {
    Idle,
    Syncing,
    Synced(i64),
    Offline,
    /// Máy chủ bảo gọi chậm lại (429): tự thử lại sau một phút.
    Waiting,
    SignedOut,
    /// Máy chưa có khóa mã hóa: cần mở bằng passkey (Face ID).
    Locked,
    Failed(String),
}

#[derive(Clone, Copy)]
pub struct AppState {
    pub expenses: RwSignal<Vec<Expense>>,
    pub budget: RwSignal<i64>,
    pub sync: RwSignal<SyncStatus>,
    /// Bộ lọc của Feed, giữ khi đổi tab.
    pub feed: RwSignal<FeedFilter>,
}

impl AppState {
    pub fn provide() {
        let state = AppState {
            expenses: RwSignal::new(Vec::new()),
            budget: RwSignal::new(prefs::daily_budget()),
            sync: RwSignal::new(SyncStatus::Idle),
            feed: RwSignal::new(FeedFilter::default()),
        };
        provide_context(state);
        spawn_local(async move {
            if let Ok(all) = db::all_expenses().await {
                state.expenses.set(all);
            }
            crate::splash::hide();
            sync::trigger(state);
        });
    }

    pub fn get() -> Self {
        expect_context()
    }

    /// Cập nhật bản sao trong bộ nhớ (đã ghi IndexedDB ở nơi gọi). Bản cũ hơn không đè bản mới.
    pub fn put_local(&self, e: Expense) {
        self.expenses.update(|v| match v.iter_mut().find(|x| x.id == e.id) {
            Some(slot) if !slot.newer_than(&e) => *slot = e,
            Some(_) => {}
            None => v.push(e),
        });
    }

    /// Người dùng thêm/sửa/xóa: ghi máy trước, rồi đồng bộ nền.
    pub async fn save(&self, mut e: Expense) -> db::Res<()> {
        if !e.is_valid() {
            return Err("Khoản chi không hợp lệ".into());
        }
        // Đồng hồ máy chạy chậm vẫn phải thắng bản đang có, nếu không server sẽ lặng lẽ bỏ qua.
        if let Some(prev) = self.expenses.with_untracked(|v| v.iter().find(|x| x.id == e.id).map(|x| x.updated_at)) {
            e.updated_at = e.updated_at.max(prev + 1);
        }
        db::save_expense(&e, true).await?;
        self.put_local(e);
        sync::trigger(*self);
        Ok(())
    }
}
