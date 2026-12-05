//! Capy vẽ bằng SVG inline: nét mặt theo tâm trạng, đội một món trong tủ đồ.
//! Cùng nét vẽ với /img/capy.svg (viewBox 0 -4 120 114).

use capy_core::play::Mood;
use leptos::prelude::*;

#[component]
pub fn Capy(#[prop(into)] mood: Signal<Mood>, #[prop(into)] wear: Signal<String>, #[prop(default = 104)] size: u32) -> impl IntoView {
    view! { <span class="capy" style=format!("width:{size}px") inner_html=move || svg(mood.get(), &wear.get()) /> }
}

pub fn svg(mood: Mood, wear: &str) -> String {
    let (eyes, mouth) = match mood {
        Mood::Happy => (r#"<path d="M35 48q5.5-5 11 0M74 48q5.5-5 11 0"/>"#, "M54 77q6 4 12 0"),
        Mood::Worried => (
            r##"<circle cx="40.5" cy="48" r="3.4" fill="#1B2340" stroke="none"/><circle cx="79.5" cy="48" r="3.4" fill="#1B2340" stroke="none"/><path d="M34 41l11-4M86 41l-11-4" stroke-width="2.5"/>"##,
            "M55 78h10",
        ),
        Mood::Sad => (
            r##"<path d="M35 46q5.5 5 11 0M74 46q5.5 5 11 0"/><path d="M99 33q5 7 0 10q-5-3 0-10z" fill="#8FB4FF" stroke-width="2"/>"##,
            "M54 80q6-5 12 0",
        ),
    };
    // Khăn quàng nằm dưới mõm; các món khác đội lên trên cùng.
    let (under, over) = match wear {
        "khan" => (KHAN, ""),
        "nonla" => ("", NONLA),
        "kinh" => ("", KINH),
        "mulen" => ("", MULEN),
        "tainghe" => ("", TAINGHE),
        "hoamai" => ("", HOAMAI),
        "vuongmien" => ("", VUONGMIEN),
        _ => ("", QUYT),
    };
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 -4 120 114" fill="none" stroke="#1B2340" stroke-width="3" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
<ellipse cx="60" cy="105" rx="38" ry="4" fill="#1B2340" fill-opacity=".14" stroke="none"/>
<circle cx="31" cy="27" r="8" fill="#A86E44"/><circle cx="89" cy="27" r="8" fill="#A86E44"/>
<rect x="32" y="88" width="16" height="14" rx="6" fill="#A86E44"/><rect x="72" y="88" width="16" height="14" rx="6" fill="#A86E44"/>
<path d="M20 62C20 33 37 20 60 20s40 13 40 42v16c0 13-10 21-24 21H44c-14 0-24-8-24-21z" fill="#C98B5A"/>
<ellipse cx="30" cy="62" rx="6" ry="4" fill="#FF9E7A" stroke="none"/><ellipse cx="90" cy="62" rx="6" ry="4" fill="#FF9E7A" stroke="none"/>
{under}{eyes}
<rect x="38" y="56" width="44" height="32" rx="16" fill="#A86E44"/>
<ellipse cx="52" cy="66" rx="3" ry="2.4" fill="#1B2340" stroke="none"/><ellipse cx="68" cy="66" rx="3" ry="2.4" fill="#1B2340" stroke="none"/>
<path d="{mouth}" stroke-width="2.5"/>
{over}</svg>"##
    )
}

const QUYT: &str = r##"<circle cx="60" cy="13" r="10" fill="#FF7A1A"/><path d="M60 3c3-6 10-6 13-3-3 5-9 6-13 3z" fill="#2EC4A0" stroke-width="2.2"/><path d="M55 10a5 5 0 0 1 4-3" stroke="#FFFFFF" stroke-width="2"/>"##;
const NONLA: &str = r##"<path d="M16 31L60 1l44 30q-44 9-88 0z" fill="#F2CB6B"/><path d="M38 16l3 17M60 1v34M82 16l-3 17" stroke-width="2"/>"##;
const KINH: &str = r##"<rect x="30" y="40" width="23" height="15" rx="6" fill="#1B2340"/><rect x="67" y="40" width="23" height="15" rx="6" fill="#1B2340"/><path d="M53 46h14"/><path d="M35 44h6M72 44h6" stroke="#FFFFFF" stroke-width="2"/>"##;
const KHAN: &str = r##"<path d="M23 80h74v9a6 6 0 0 1-6 6H29a6 6 0 0 1-6-6z" fill="#FF7A1A"/><rect x="74" y="88" width="12" height="15" rx="4" fill="#FF7A1A"/><path d="M36 84v7M50 84v7M64 84v7" stroke="#FFD84D" stroke-width="2.5"/>"##;
const MULEN: &str = r##"<path d="M25 35C25 9 95 9 95 35z" fill="#2EC4A0"/><rect x="23" y="28" width="74" height="10" rx="5" fill="#FFD84D"/><circle cx="60" cy="9" r="6" fill="#FBF6EC"/>"##;
const TAINGHE: &str = r##"<path d="M26 42C26 4 94 4 94 42" stroke-width="5"/><rect x="17" y="34" width="14" height="22" rx="7" fill="#FF7A1A"/><rect x="89" y="34" width="14" height="22" rx="7" fill="#FF7A1A"/>"##;
const HOAMAI: &str = r##"<g fill="#FFD84D" stroke-width="2"><circle cx="90" cy="13" r="5.5"/><circle cx="96.7" cy="17.9" r="5.5"/><circle cx="94.1" cy="25.8" r="5.5"/><circle cx="85.9" cy="25.8" r="5.5"/><circle cx="83.3" cy="17.9" r="5.5"/></g><circle cx="90" cy="20" r="3.2" fill="#FF7A1A" stroke-width="2"/>"##;
const VUONGMIEN: &str = r##"<path d="M38 25L42 4l9 11 9-15 9 15 9-11 4 21z" fill="#FFD84D"/><circle cx="60" cy="18" r="3" fill="#FF7A1A" stroke-width="2"/>"##;
