use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    #[default]
    Food,
    Drink,
    Ride,
    Shop,
    Snack,
    Other,
}

impl Category {
    pub const ALL: [Category; 6] = [
        Category::Food,
        Category::Drink,
        Category::Ride,
        Category::Shop,
        Category::Snack,
        Category::Other,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Category::Food => "Ăn uống",
            Category::Drink => "Đồ uống",
            Category::Ride => "Di chuyển",
            Category::Shop => "Mua sắm",
            Category::Snack => "Ăn vặt",
            Category::Other => "Khác",
        }
    }

    /// Mã lưu trong database — trùng với tên serde (`snake_case`).
    pub fn code(self) -> &'static str {
        match self {
            Category::Food => "food",
            Category::Drink => "drink",
            Category::Ride => "ride",
            Category::Shop => "shop",
            Category::Snack => "snack",
            Category::Other => "other",
        }
    }

    /// Khóa dùng cho icon (`icons.svg#<key>`) và biến màu CSS (`--<key>`).
    pub fn key(self) -> &'static str {
        match self {
            Category::Food => "food",
            Category::Drink => "drink",
            Category::Ride => "ride",
            Category::Shop => "shop",
            Category::Snack => "boba",
            Category::Other => "more",
        }
    }

    pub fn from_key(s: &str) -> Option<Category> {
        Category::ALL.into_iter().find(|c| c.key() == s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_roundtrip() {
        for c in Category::ALL {
            assert_eq!(Category::from_key(c.key()), Some(c));
        }
    }

    /// Server ghi `code()` vào D1 rồi đọc lại bằng serde — hai bên phải khớp.
    #[test]
    fn code_matches_serde() {
        for c in Category::ALL {
            assert_eq!(serde_json::to_string(&c).unwrap(), format!("\"{}\"", c.code()));
        }
    }
}
