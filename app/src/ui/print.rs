//! The print view: a build order on paper for players who are not pros.
//!
//! A pro keeps the timings; most players cannot, but they can keep the
//! supply. So each step reads supply first, then what to make and the
//! game's hotkey for it, and the time last, as a reference:
//! `8/9 - [icon] Pylon (BP) → 0:50`. Each column holds as many steps as
//! the paper has room for, filled top to bottom, then left to right; a
//! section takes one, two or three columns as it needs, centred, and the
//! text shrinks only when a line would not fit. The page lays itself out
//! for the paper chosen in it (A4 or Letter).
//!
//! The page is written as HTML with the icons inside it and opened in the
//! browser, whose print dialog previews it, prints it or saves it as PDF.
//! It is black and white: the icons are grey and nothing relies on colour.

use std::fmt::Write;

use replay::build_order::Item;

use crate::strings as s;

/// One step on paper.
pub struct Row {
    /// Supply used and available, in half units.
    pub supply_x2: u16,
    pub cap_x2: u16,
    pub item: Item,
    pub level: u8,
    pub frame: u32,
    /// A worker sent to scout: no supply, the time takes its place.
    pub scout: bool,
}

/// A titled list of steps: a player's line, or a variation.
pub struct Section {
    pub title: String,
    /// What the section is for, under its title (a variation's trigger).
    pub note: String,
    pub rows: Vec<Row>,
}

/// The game's default hotkeys (English), as a player presses them: a worker
/// builds basic structures with `B` and advanced ones with `V`; units,
/// add-ons, morphs and research take one key at the building that makes them.
///
/// Every letter comes from the game's own `stat_txt.tbl`, whose button
/// strings start with their hotkey. The table and its sources are in
/// `docs/HOTKEYS.md`; never add a key that is not there.
pub fn hotkey(item: Item) -> &'static str {
    match item {
        Item::Unit(id) | Item::Building(id) => match id {
            // Terran units.
            0 => "M",
            1 => "G",
            2 => "V",
            3 => "G",
            5 => "T",
            7 => "S",
            8 => "W",
            9 => "V",
            11 => "D",
            12 => "B",
            14 => "N",
            32 => "F",
            34 => "C",
            58 => "Y",
            // Terran buildings: basic, advanced, add-ons.
            106 => "BC",
            109 => "BS",
            110 => "BR",
            111 => "BB",
            112 => "BA",
            122 => "BE",
            124 => "BT",
            125 => "BU",
            113 => "VF",
            114 => "VS",
            116 => "VI",
            123 => "VA",
            107 | 115 | 117 | 120 => "C",
            108 => "N",
            118 => "P",
            // Zerg units (from larvae, then morphs).
            37 => "Z",
            38 => "H",
            39 => "U",
            41 => "D",
            42 => "O",
            43 => "M",
            44 => "G",
            45 => "Q",
            46 => "F",
            47 => "S",
            50 => "I",
            62 => "D",
            103 => "L",
            // Zerg buildings: basic, advanced, morphs.
            131 => "BH",
            143 => "BC",
            149 => "BE",
            142 => "BS",
            139 => "BV",
            135 => "BD",
            141 => "VS",
            138 => "VQ",
            134 => "VN",
            140 => "VU",
            136 => "VD",
            132 => "L",
            133 => "H",
            137 => "G",
            146 => "U",
            144 => "S",
            // Protoss units.
            60 => "O",
            61 => "K",
            63 | 68 => "R",
            64 => "P",
            65 => "Z",
            66 => "D",
            67 => "T",
            69 => "S",
            70 => "S",
            71 => "A",
            72 => "C",
            83 => "V",
            84 => "O",
            // Protoss buildings: basic, advanced.
            154 => "BN",
            156 => "BP",
            157 => "BA",
            160 => "BG",
            166 => "BF",
            162 => "BC",
            164 => "BY",
            172 => "BB",
            155 => "VR",
            167 => "VS",
            163 => "VC",
            171 => "VB",
            169 => "VF",
            165 => "VT",
            159 => "VO",
            170 => "VA",
            _ => "",
        },
        Item::Tech(id) => match id {
            0x00 => "T",
            0x01 => "L",
            0x02 => "E",
            0x03 => "M",
            0x05 => "S",
            0x07 => "I",
            0x08 => "Y",
            0x09 => "C",
            0x0a => "C",
            0x0b => "B",
            0x0d => "B",
            0x0f => "G",
            0x10 => "C",
            0x11 => "E",
            0x13 => "P",
            0x14 => "H",
            0x15 => "R",
            0x16 => "S",
            0x18 => "R",
            0x19 => "D",
            0x1b => "M",
            0x1e => "F",
            0x1f => "E",
            0x20 => "L",
            0x0c => "I",
            0x0e => "S",
            0x12 => "R",
            0x17 => "A",
            0x1c => "R",
            _ => "",
        },
        Item::Upgrade(id) => match id {
            0x00 => "A",
            0x01 => "P",
            0x02 => "H",
            0x03 => "C",
            0x04 => "C",
            0x05 => "A",
            0x06 => "A",
            0x07 => "W",
            0x08 => "W",
            0x09 => "S",
            0x0a => "M",
            0x0b => "A",
            0x0c => "A",
            0x0d => "W",
            0x0e => "W",
            0x0f => "S",
            0x10 => "U",
            0x11 => "I",
            0x13 => "T",
            0x14 => "O",
            0x15 => "M",
            0x16 => "A",
            0x17 => "C",
            0x18 => "V",
            0x19 => "A",
            0x1a => "P",
            0x1b => "M",
            0x1c => "A",
            0x1d => "M",
            0x1e => "G",
            0x1f => "G",
            0x20 => "M",
            0x21 => "S",
            0x22 => "L",
            0x23 => "S",
            0x24 => "C",
            0x25 => "G",
            0x26 => "S",
            0x27 => "G",
            0x28 => "K",
            0x29 => "A",
            0x2a => "G",
            0x2b => "C",
            0x2c => "K",
            0x2f => "J",
            0x31 => "T",
            0x33 => "D",
            0x34 => "C",
            0x35 => "A",
            0x36 => "C",
            0x12 => "B",
            _ => "",
        },
        Item::Scout => "",
    }
}

/// The page: a heading, then each section in three columns.
pub fn page(title: &str, subtitle: &str, sections: &[Section]) -> String {
    let t = s::tr();
    let mut icons: Vec<(Item, String)> = Vec::new();
    let mut body = String::new();
    for sec in sections {
        let _ = write!(body, "<section data-title=\"{}\" data-note=\"{}\">", esc(&sec.title), esc(&sec.note));
        for r in &sec.rows {
            if !icons.iter().any(|(i, _)| *i == r.item)
                && let Some(png) = crate::ui::icons::png(r.item)
            {
                icons.push((r.item, support::json::base64(&png)));
            }
            let supply = buildorder::bo::supply_text(r.supply_x2, r.cap_x2);
            let (used, cap) = supply.split_once('/').unwrap_or((&supply, ""));
            let key = hotkey(r.item);
            let key = if key.is_empty() { String::new() } else { format!(" <span class=\"key\">({key})</span>") };
            let icon = match icons.iter().position(|(i, _)| *i == r.item) {
                Some(k) => format!("<span class=\"icon i{k}\"></span>"),
                None => "<span class=\"icon\"></span>".to_owned(),
            };
            if r.scout {
                let _ = write!(
                    body,
                    "<div class=\"r sc\"><span class=\"s\"><b>{}</b></span><span class=\"d\">⇢</span>{icon}<span class=\"n\"><i>{}</i></span><span class=\"t\"></span></div>",
                    buildorder::bo::clock(r.frame),
                    esc(t.scout_step)
                );
                continue;
            }
            let _ = write!(
                body,
                "<div class=\"r\"><span class=\"s\"><b>{}</b><small>/{}</small></span><span class=\"d\">-</span>{icon}<span class=\"n\">{}{key}</span><span class=\"t\">→ {}</span></div>",
                esc(used),
                esc(cap),
                esc(&buildorder::bo::item_name(r.item, r.level)),
                buildorder::bo::clock(r.frame)
            );
        }
        body.push_str("</section>");
    }
    let mut css_icons = String::new();
    for (k, (_, b64)) in icons.iter().enumerate() {
        let _ = writeln!(css_icons, ".i{k}{{background-image:url(data:image/png;base64,{b64})}}");
    }
    // The app's icon beside its name, top right of the first page.
    let logo = support::json::base64(include_bytes!("../../../assets/app-icon-preview.png"));
    format!(
        r##"<!doctype html>
<html lang="{lang}">
<head>
<meta charset="utf-8">
<title>{title}</title>
<style id="paper"></style>
<style>
* {{ box-sizing: border-box; }}
body {{ font: 13px/1.2 "Segoe UI", Arial, sans-serif; color: #000; background: #e6e6e6; margin: 0; -webkit-print-color-adjust: exact; print-color-adjust: exact; }}
.bar {{ position: sticky; top: 0; z-index: 1; background: #f7f7f7; border-bottom: 1px solid #ccc; padding: 10px 16px; display: flex; gap: 14px; align-items: center; }}
.bar button, .bar select {{ font: inherit; padding: 5px 14px; border: 1px solid #000; background: #fff; border-radius: 4px; cursor: pointer; }}
.bar span {{ color: #444; }}
#data {{ display: none; }}
.page {{ background: #fff; margin: 16px auto; box-shadow: 0 1px 6px rgba(0,0,0,.25); overflow: hidden; }}
.inner {{ display: flex; flex-direction: column; }}
header {{ height: 14mm; display: flex; align-items: baseline; gap: 10px; border-bottom: 2px solid #000; padding-top: 2mm; }}
header h1 {{ font-size: 20px; margin: 0; white-space: nowrap; }}
header .sub {{ color: #333; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }}
header .app {{ margin-left: auto; display: flex; align-items: center; gap: 6px; padding: 3px 8px 3px 4px; border: 1px solid #ccc; border-radius: 6px; font-size: 10.5px; font-weight: 600; letter-spacing: .02em; color: #333; white-space: nowrap; }}
header .app img {{ width: 18px; height: 18px; display: block; }}
.sec {{ height: 9mm; display: flex; align-items: flex-end; gap: 10px; padding-bottom: 1mm; }}
.sec h2 {{ font-size: 14px; margin: 0; text-transform: uppercase; letter-spacing: .04em; white-space: nowrap; }}
.sec .note {{ color: #333; font-style: italic; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }}
.cols {{ display: flex; justify-content: center; gap: 4mm; overflow: hidden; }}
.col {{ display: grid; grid-template-columns: repeat(5, max-content); grid-auto-rows: 8mm; align-items: center; column-gap: 1.6mm; align-content: start; }}
.col + .col {{ border-left: 1px solid #bbb; padding-left: 4mm; }}
.r {{ display: contents; }}
.r > * {{ border-bottom: 1px solid #ddd; height: 100%; display: flex; align-items: center; }}
.s {{ white-space: nowrap; }}
.sc > * {{ border-top: 1px dashed #000; border-bottom: 1px dashed #000; }}
.sc .s b {{ font-size: 1.3em; }}
.s b {{ font-size: 2em; line-height: 1; }}
.s small {{ font-size: 1em; }}
.d {{ font-weight: bold; }}
.icon {{ width: 2.15em; background-size: contain; background-repeat: no-repeat; background-position: center; filter: grayscale(1) contrast(1.2); }}
.n {{ white-space: nowrap; }}
.key {{ font-family: Consolas, monospace; font-weight: bold; margin-left: .3em; }}
.t {{ font-size: .85em; color: #444; white-space: nowrap; }}
footer {{ height: 7mm; margin-top: auto; border-top: 1px solid #999; padding-top: 1mm; font-size: 11px; color: #333; overflow: hidden; }}
@media print {{
  body {{ background: #fff; }}
  .bar {{ display: none; }}
  .page {{ margin: 0; box-shadow: none; break-after: page; }}
  .page:last-child {{ break-after: auto; }}
}}
{css_icons}</style>
</head>
<body>
<div class="bar"><button onclick="print()">{print}</button>
<label>{paper_label} <select id="size"><option value="a4">A4</option><option value="letter">{letter}</option></select></label>
<span>{hint}</span></div>
<div id="data">{body}</div>
<div id="pages"></div>
<script>
// Lays the steps out on the chosen paper: each column holds as many steps
// as the page has room for, a section takes one, two or three columns as
// it needs, centred, and the text shrinks when a line would not fit.
const PAPERS = {{ a4: [210, 297], letter: [215.9, 279.4] }};
const MARGIN = 12, ROW = 8, HEAD = 14, SEC = 9, FOOT = 7;
const T = {{ title: {title_js}, sub: {sub_js}, footer: {footer_js} }};
function el(tag, cls, html) {{ const e = document.createElement(tag); if (cls) e.className = cls; if (html !== undefined) e.innerHTML = html; return e; }}
function text(tag, cls, s) {{ const e = el(tag, cls); e.textContent = s; return e; }}
function build() {{
  const [pw, ph] = PAPERS[document.getElementById("size").value];
  document.getElementById("paper").textContent = "@page {{ size: " + pw + "mm " + ph + "mm; margin: " + MARGIN + "mm; }}";
  const W = pw - 2 * MARGIN, H = ph - 2 * MARGIN;
  const out = document.getElementById("pages");
  out.replaceChildren();
  function brand() {{
    const b = el("span", "app");
    const img = document.createElement("img");
    img.src = "data:image/png;base64,{logo}"; img.alt = "";
    b.append(img, document.createTextNode("Build Order Studio"));
    return b;
  }}
  let page, left;
  function newPage(first) {{
    page = el("div", "page");
    page.style.width = W + "mm"; page.style.height = H + "mm";
    const inner = el("div", "inner"); inner.style.height = H + "mm";
    page.append(inner); out.append(page);
    left = H;
    if (first) {{
      const h = el("header");
      h.append(text("h1", "", T.title), text("span", "sub", T.sub), brand());
      inner.append(h); left -= HEAD;
    }}
    return inner;
  }}
  let inner = newPage(true);
  const blocks = [];
  for (const sec of document.querySelectorAll("#data section")) {{
    const rows = [...sec.children];
    let i = 0, cont = false;
    while (i < rows.length) {{
      let k = Math.floor((left - SEC) / ROW);
      if (k < 3) {{ inner = newPage(false); k = Math.floor((left - SEC) / ROW); }}
      const n = Math.min(rows.length - i, 3 * k);
      const s = el("div", "sec");
      s.append(text("h2", "", sec.dataset.title + (cont ? " …" : "")));
      if (sec.dataset.note && !cont) s.append(text("span", "note", sec.dataset.note));
      const cols = el("div", "cols");
      for (let c = 0; c * k < n; c++) {{
        const col = el("div", "col");
        for (const r of rows.slice(i + c * k, i + Math.min((c + 1) * k, n))) col.append(r.cloneNode(true));
        cols.append(col);
      }}
      inner.append(s, cols);
      blocks.push(cols);
      left -= SEC + Math.min(n, k) * ROW;
      i += n; cont = true;
    }}
  }}
  if (left < FOOT) inner = newPage(false);
  inner.append(text("footer", "", T.footer));
  // Smaller text where a block is wider than the page.
  for (const b of blocks) {{
    let size = 13;
    while (b.scrollWidth > b.clientWidth + 1 && size > 8) {{ size -= 0.5; b.style.fontSize = size + "px"; }}
  }}
}}
document.getElementById("size").onchange = build;
build();
</script>
</body>
</html>
"##,
        lang = crate::i18n::active().code(),
        title = esc(title),
        print = esc(t.btn_print),
        hint = esc(t.print_hint),
        paper_label = esc(t.print_paper),
        letter = esc(t.print_letter),
        title_js = js(title),
        sub_js = js(subtitle),
        footer_js = js(t.print_footer),
    )
}

/// A string for the page's script (never closes the script element).
fn js(text: &str) -> String {
    support::json::quote(text).replace("</", r"<\/")
}

fn esc(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkeys_follow_the_game() {
        assert_eq!(hotkey(Item::Building(156)), "BP");
        assert_eq!(hotkey(Item::Building(163)), "VC");
        assert_eq!(hotkey(Item::Building(167)), "VS");
        assert_eq!(hotkey(Item::Unit(66)), "D");
        // Checked against stat_txt.tbl: easy to get wrong from memory.
        assert_eq!(hotkey(Item::Unit(60)), "O"); // Corsair
        assert_eq!(hotkey(Item::Tech(0x03)), "M"); // Spider Mines
        assert_eq!(hotkey(Item::Tech(0x05)), "S"); // Siege Tech
        assert_eq!(hotkey(Item::Upgrade(0x14)), "O"); // Ocular Implants
        assert_eq!(hotkey(Item::Upgrade(0x08)), "W"); // Vehicle Weapons
        assert_eq!(hotkey(Item::Upgrade(0x33)), "D"); // Caduceus Reactor
        // Every item of the tables has a key.
        for d in replay::data::UNITS {
            assert!(!hotkey(Item::Unit(d.id)).is_empty(), "{}", d.name);
        }
        for d in replay::data::TECHS {
            assert!(!hotkey(Item::Tech(d.id)).is_empty(), "{}", d.name);
        }
        for d in replay::data::UPGRADES {
            assert!(!hotkey(Item::Upgrade(d.id)).is_empty(), "{}", d.name);
        }
    }

    #[test]
    fn page_has_supply_first_and_icons() {
        let rows = vec![Row { supply_x2: 16, cap_x2: 18, item: Item::Building(156), level: 0, frame: 1200, scout: false }];
        let html = page("2 Gateway", "PvZ", &[Section { title: "Main".into(), note: String::new(), rows }]);
        assert!(html.contains("<b>8</b><small>/9</small>"));
        assert!(!html.contains("<script>alert"));
        assert!(html.contains("(BP)"));
        assert!(html.contains("→ 0:50"));
        assert!(html.contains("data:image/png;base64,"));
    }

    #[test]
    fn scouting_row_has_time_instead_of_supply() {
        let rows = vec![Row { supply_x2: 0, cap_x2: 0, item: Item::Unit(64), level: 0, frame: 1659, scout: true }];
        let html = page("t", "s", &[Section { title: "p".into(), note: String::new(), rows }]);
        assert!(html.contains("<div class=\"r sc\"><span class=\"s\"><b>1:09</b></span><span class=\"d\">⇢</span>"));
    }
}
