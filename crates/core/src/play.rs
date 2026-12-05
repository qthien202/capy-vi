//! Nuôi Capy: tâm trạng, tủ đồ mở khóa theo thành tích, thử thách tuần.
//! Mọi thứ suy ra từ các khoản chi (đã đồng bộ, mã hóa) nên đổi máy vẫn còn; không lưu thêm gì.
// ponytail: tính bằng ngân sách hiện tại cho cả những ngày cũ — lưu lịch sử ngân sách khi cần chính xác hơn.

/// Một ngày, cũ → mới; phần tử cuối là hôm nay (chưa xong).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Day {
    pub spent: i64,
    pub logged: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Progress {
    /// Tổng ngân sách chưa dùng của các ngày đã xong có ghi chi.
    pub saved: i64,
    /// Chuỗi ngày ghi chi dài nhất (tính cả hôm nay).
    pub best_streak: usize,
    /// Chuỗi ngày đã xong, có ghi chi và không lố ngân sách, dài nhất.
    pub best_under: usize,
    pub photos: usize,
}

pub fn progress(days: &[Day], budget: i64, photos: usize) -> Progress {
    let done = &days[..days.len().saturating_sub(1)];
    let under = |d: &Day| d.logged && d.spent <= budget;
    Progress {
        saved: done.iter().filter(|d| under(d)).map(|d| budget - d.spent).sum(),
        best_streak: longest(days, |d| d.logged),
        best_under: longest(done, under),
        photos,
    }
}

fn longest(days: &[Day], ok: impl Fn(&Day) -> bool) -> usize {
    days.iter().fold((0, 0), |(run, best), d| if ok(d) { (run + 1, best.max(run + 1)) } else { (0, best) }).1
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Goal {
    Free,
    Streak(usize),
    Under(usize),
    Saved(i64),
    Photos(usize),
}

impl Goal {
    /// (đã có, cần có)
    pub fn status(self, p: &Progress) -> (i64, i64) {
        match self {
            Goal::Free => (1, 1),
            Goal::Streak(n) => (p.best_streak as i64, n as i64),
            Goal::Under(n) => (p.best_under as i64, n as i64),
            Goal::Saved(n) => (p.saved, n),
            Goal::Photos(n) => (p.photos as i64, n as i64),
        }
    }

    pub fn done(self, p: &Progress) -> bool {
        let (have, need) = self.status(p);
        have >= need
    }
}

pub struct Wear {
    pub key: &'static str,
    pub name: &'static str,
    pub goal: Goal,
}

/// Món đầu là quả quýt quen thuộc, luôn có.
pub const WEARS: [Wear; 8] = [
    Wear { key: "quyt", name: "Quả quýt", goal: Goal::Free },
    Wear { key: "nonla", name: "Nón lá", goal: Goal::Streak(3) },
    Wear { key: "kinh", name: "Kính râm", goal: Goal::Saved(200_000) },
    Wear { key: "khan", name: "Khăn quàng", goal: Goal::Photos(10) },
    Wear { key: "mulen", name: "Mũ len", goal: Goal::Under(5) },
    Wear { key: "tainghe", name: "Tai nghe", goal: Goal::Streak(7) },
    Wear { key: "hoamai", name: "Hoa mai", goal: Goal::Saved(1_000_000) },
    Wear { key: "vuongmien", name: "Vương miện", goal: Goal::Streak(30) },
];

/// Hũ tiết kiệm: còn `left` thì mất bao nhiêu ngày nữa nếu để dành như các ngày đã xong gần đây
/// (`recent`, cuối là hôm nay — không tính). Chưa để dành được gì → không đoán.
pub fn eta_days(left: i64, recent: &[Day], budget: i64) -> Option<i64> {
    let done = &recent[..recent.len().saturating_sub(1)];
    let saved: i64 = done.iter().filter(|d| d.logged && d.spent <= budget).map(|d| budget - d.spent).sum();
    if left <= 0 || saved <= 0 || done.is_empty() {
        return None;
    }
    let per_day = saved as f64 / done.len() as f64;
    Some((left as f64 / per_day).ceil() as i64)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mood {
    Happy,
    Worried,
    Sad,
}

/// Vui khi còn hơn 30% ngân sách, lo khi sắp hết, buồn khi lố.
pub fn mood(spent: i64, budget: i64) -> Mood {
    if spent > budget {
        Mood::Sad
    } else if spent * 10 > budget * 7 {
        Mood::Worried
    } else {
        Mood::Happy
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Count {
    Logged,
    Under,
    Photos,
}

#[derive(PartialEq)]
pub struct Challenge {
    pub title: &'static str,
    pub need: usize,
    count: Count,
}

const CHALLENGES: [Challenge; 3] = [
    Challenge { title: "Ghi chi tiêu 5 ngày trong tuần", need: 5, count: Count::Logged },
    Challenge { title: "4 ngày không lố ngân sách", need: 4, count: Count::Under },
    Challenge { title: "Chụp 5 khoản có ảnh", need: 5, count: Count::Photos },
];

/// Thử thách của tuần thứ `week` (số tuần kể từ một mốc cố định) và tiến độ: `days` là các ngày
/// của tuần tới hôm nay, `photos` là số khoản có ảnh trong tuần. Ngày đang dở không tính "không lố".
pub fn challenge(week: i64, days: &[Day], budget: i64, photos: usize) -> (&'static Challenge, usize) {
    let c = &CHALLENGES[week.rem_euclid(CHALLENGES.len() as i64) as usize];
    let done = &days[..days.len().saturating_sub(1)];
    let have = match c.count {
        Count::Logged => days.iter().filter(|d| d.logged).count(),
        Count::Under => done.iter().filter(|d| d.logged && d.spent <= budget).count(),
        Count::Photos => photos,
    };
    (c, have.min(c.need))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(spent: i64) -> Day {
        Day { spent, logged: true }
    }
    const SKIP: Day = Day { spent: 0, logged: false };

    #[test]
    fn progress_counts_finished_days_only() {
        // hôm nay (cuối) chưa xong: không tính để dành / không lố
        let days = [d(100), d(400), SKIP, d(250), d(50), d(0)];
        let p = progress(&days, 300, 2);
        assert_eq!(p.saved, 200 + 50 + 250);
        assert_eq!(p.best_streak, 3); // 250, 50, hôm nay
        assert_eq!(p.best_under, 2);
        assert_eq!(progress(&[], 300, 0), Progress::default());
    }

    #[test]
    fn goals_unlock_and_stay_unlocked() {
        let p = Progress { saved: 250_000, best_streak: 3, best_under: 1, photos: 4 };
        let open: Vec<&str> = WEARS.iter().filter(|w| w.goal.done(&p)).map(|w| w.key).collect();
        assert_eq!(open, ["quyt", "nonla", "kinh"]);
        assert_eq!(Goal::Photos(10).status(&p), (4, 10));
    }

    #[test]
    fn jar_estimate() {
        // 3 ngày đã xong để dành 200 + 0 + 100 = 300 → 100/ngày
        let recent = [d(100), d(400), d(200), d(0)];
        assert_eq!(eta_days(250, &recent, 300), Some(3));
        assert_eq!(eta_days(0, &recent, 300), None);
        assert_eq!(eta_days(100, &[d(500), d(0)], 300), None);
        assert_eq!(eta_days(100, &[], 300), None);
    }

    #[test]
    fn mood_follows_spending() {
        assert_eq!(mood(0, 300), Mood::Happy);
        assert_eq!(mood(210, 300), Mood::Happy);
        assert_eq!(mood(211, 300), Mood::Worried);
        assert_eq!(mood(300, 300), Mood::Worried);
        assert_eq!(mood(301, 300), Mood::Sad);
    }

    #[test]
    fn weekly_challenge_rotates() {
        let week = [d(100), d(500), SKIP, d(10)];
        assert_eq!(challenge(0, &week, 300, 0).1, 3);
        assert_eq!(challenge(1, &week, 300, 0).1, 1); // hôm nay chưa tính
        assert_eq!(challenge(2, &week, 300, 9).1, 5);
        assert_eq!(challenge(-1, &week, 300, 9).0.title, CHALLENGES[2].title);
    }
}
