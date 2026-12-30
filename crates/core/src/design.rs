//! First proposals for the characters, made from what the script says about them.
//! They are only a starting point: the user or an AI assistant refines them.

use crate::model::*;
use crate::text::{fold, has, hash, words};

const SKINS: [&str; 6] = ["#f7d7bd", "#f2c6a0", "#dba27a", "#c08457", "#96603c", "#6b4229"];
const HAIRS: [&str; 6] = ["#2a2024", "#4a2f22", "#7a4a26", "#a8532a", "#d9a441", "#1f2a44"];
const TOPS: [&str; 8] = ["#e4572e", "#2a9d8f", "#f2b705", "#7b5ea7", "#3a86c8", "#d95d8a", "#6a994e", "#f28f3b"];
const BOTTOMS: [&str; 5] = ["#2e4a7d", "#3d405b", "#5c4742", "#264653", "#6d6875"];

/// Color words in English, Spanish and French.
const COLORS: [(&str, &str); 12] = [
    ("red rojo roja rojos rojas rouge rouges pelirroj*", "#c8402f"),
    ("orange naranja anaranjad*", "#f28f3b"),
    ("yellow amarill* jaune", "#f2c230"),
    ("green verde verdes vert verte", "#4f9d5b"),
    ("blue azul azules bleu bleue", "#3a78c8"),
    ("purple morad* violet* lila", "#7b5ea7"),
    ("pink rosa rose", "#e58ab0"),
    ("brown marron cafe castan* brun brune", "#7a4a26"),
    ("black negro negra negros negras noir noire", "#26242b"),
    ("white blanco blanca blancos blancas blanc blanche canos*", "#f1eee8"),
    ("gray grey gris grises", "#9a9aa3"),
    ("blond blonde rubi* blonds dorad* golden", "#e3b448"),
];

fn color_of(word: &str) -> Option<&'static str> {
    let w = [word.to_owned()];
    COLORS.iter().find(|(k, _)| has(&w, k)).map(|(_, c)| *c)
}

/// Color mentioned next to one of the `keys` («red hair», «pelo rojo», «camisa muy roja»).
fn color_near(ws: &[String], keys: &str) -> Option<String> {
    let at = |i: usize| ws.get(i).and_then(|w| color_of(w));
    ws.iter().enumerate().filter(|(_, w)| has(std::slice::from_ref(w), keys)).find_map(|(i, _)| {
        let before = i.checked_sub(1).and_then(at);
        before.or_else(|| at(i + 1)).or_else(|| at(i + 2)).map(str::to_owned)
    })
}

/// Proposes a look. The same name and description always give the same result.
pub fn propose(name: &str, description: &str) -> Design {
    let ws = words(description);
    let h = hash(&fold(name));
    let pick = |list: &[&str], shift: u32| list[(h >> shift) as usize % list.len()].to_owned();
    let mut d = Design {
        skin: pick(&SKINS, 3),
        hair: Hair::ALL[(h >> 7) as usize % 6],
        hair_color: pick(&HAIRS, 11),
        top_color: pick(&TOPS, 15),
        bottom_color: pick(&BOTTOMS, 19),
        accessory_color: pick(&TOPS, 23),
        height: 0.92 + (h >> 5 & 7) as f32 * 0.02,
        ..Default::default()
    };

    if has(&ws, "cat gato gata gatito gatita chat chatte kitten") {
        d.species = Species::Cat;
        d.height = 0.72;
        d.head = 1.2;
        d.hair = Hair::Bald;
        d.skin = ws.iter().find_map(|w| color_of(w)).unwrap_or("#f28f3b").into();
    } else if has(&ws, "robot robots androide android robotic*") {
        d.species = Species::Robot;
        d.hair = Hair::Bald;
        d.skin = "#b9c4cf".into();
        d.eye_color = "#39d0ff".into();
    }
    if has(&ws, "boy girl kid child nino nina ninos ninas pequen* small garcon fille enfant") {
        d.height = 0.72;
        d.head = 1.25;
    }
    if has(&ws, "tall alto alta grand grande giant gigante") {
        d.height = (d.height + 0.18).min(1.3);
    }
    if has(&ws, "short bajo baja bajito bajita petit petite") && !has(&ws, "hair pelo cabello cheveux") {
        d.height = (d.height - 0.14).max(0.6);
    }
    if has(&ws, "fat chubby gord* robust* strong fuerte musculos* gros grosse") {
        d.build = 1.35;
    }
    if has(&ws, "thin slim delgad* flac* skinny mince maigre") {
        d.build = 0.8;
    }
    let old = has(&ws, "old elderly ancian* viej* abuel* grandfather grandmother grandpa grandma vieux vieille");
    if old {
        d.hair_color = "#d8d6d2".into();
    }
    for (keys, hair) in [
        ("bald calvo calva chauve", Hair::Bald),
        ("curly rizad* chin* boucl*", Hair::Curly),
        ("ponytail coleta", Hair::Ponytail),
        ("bun chongo chignon", Hair::Bun),
        ("spiky puntas erizad*", Hair::Spiky),
    ] {
        if d.species == Species::Human && has(&ws, keys) {
            d.hair = hair;
        }
    }
    const HAIR: &str = "hair pelo cabello cheveux";
    if let Some(i) = ws.iter().position(|w| has(std::slice::from_ref(w), HAIR)) {
        let near = &ws[i.saturating_sub(2)..(i + 3).min(ws.len())];
        if has(near, "long larg* longs") {
            d.hair = Hair::Long;
        } else if has(near, "short cort* courts") {
            d.hair = Hair::Short;
        }
    }
    if let Some(c) = color_near(&ws, HAIR) {
        d.hair_color = c;
    } else if has(&ws, "redhead pelirroj* rousse roux") {
        d.hair_color = "#c8502b".into();
    } else if has(&ws, "blond* rubi*") {
        d.hair_color = "#e3b448".into();
    }
    if has(&ws, "dress vestido falda skirt robe jupe") {
        d.outfit = Outfit::Dress;
    } else if has(&ws, "coat abrigo gabardina bata manteau scientist cientific* doctor doctora detective") {
        d.outfit = Outfit::Coat;
        if has(&ws, "scientist cientific* doctor doctora bata") {
            d.top_color = "#f1eee8".into();
        }
    }
    if let Some(c) = color_near(&ws, "dress vestido shirt camisa camiseta playera t coat abrigo sweater sueter chaqueta jacket robe chemise manteau") {
        d.top_color = c;
    }
    if let Some(c) = color_near(&ws, "pants pantalon pantalones trousers jeans falda skirt jupe") {
        d.bottom_color = c;
    }
    for (keys, acc) in [
        ("glasses lentes gafas anteojos lunettes", Accessory::Glasses),
        ("hat sombrero chapeau detective", Accessory::Hat),
        ("cap gorra casquette", Accessory::Cap),
        ("bow lazo noeud", Accessory::Bow),
        ("scarf bufanda echarpe", Accessory::Scarf),
        ("beard barba barbud* barbe", Accessory::Beard),
    ] {
        if has(&ws, keys) {
            d.accessory = acc;
            if let Some(c) = color_near(&ws, keys) {
                d.accessory_color = c;
            }
            break;
        }
    }
    d
}
