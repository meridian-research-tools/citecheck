//! Deterministic text normalisation and similarity (no AI, no network).

fn fold_char(c: char, out: &mut String) {
    match c {
        '\u{0300}'..='\u{036f}' => {}
        'ı' | 'İ' | 'I' | 'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => out.push('i'),
        'ş' | 'Ş' | 'š' | 'Š' | 'ś' | 'Ś' => out.push('s'),
        'ç' | 'Ç' | 'č' | 'Č' | 'ć' | 'Ć' => out.push('c'),
        'ğ' | 'Ğ' => out.push('g'),
        'ö' | 'Ö' | 'ó' | 'ò' | 'ô' | 'õ' | 'ø' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ø' => out.push('o'),
        'ü' | 'Ü' | 'ú' | 'ù' | 'û' | 'Ú' | 'Ù' | 'Û' => out.push('u'),
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'Á' | 'À' | 'Â' | 'Ä' | 'Ã' | 'Å' => out.push('a'),
        'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => out.push('e'),
        'ñ' | 'Ñ' => out.push('n'),
        'ý' | 'ÿ' | 'Ý' => out.push('y'),
        'ž' | 'Ž' => out.push('z'),
        'ř' | 'Ř' => out.push('r'),
        'ł' | 'Ł' => out.push('l'),
        'ß' => out.push_str("ss"),
        'æ' | 'Æ' => out.push_str("ae"),
        'œ' | 'Œ' => out.push_str("oe"),
        '’' | '\'' | '`' => {}
        c if c.is_alphanumeric() => {
            for l in c.to_lowercase() {
                out.push(l);
            }
        }
        _ => out.push(' '),
    }
}

/// Lowercase, fold diacritics (Turkish aware), strip punctuation, collapse whitespace.
pub fn normalize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        fold_char(c, &mut out);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Normalised surname key: last token of the normalised name.
pub fn surname_key(s: &str) -> String {
    normalize(s).split(' ').last().unwrap_or("").to_string()
}

pub fn tokens(s: &str) -> Vec<String> {
    normalize(s).split(' ').filter(|t| !t.is_empty()).map(String::from).collect()
}

pub fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.is_empty() {
        return b.len();
    }
    if b.is_empty() {
        return a.len();
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0; b.len() + 1];
    for i in 1..=a.len() {
        cur[0] = i;
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// 1 - normalised Levenshtein distance, on normalised strings.
pub fn lev_ratio(a: &str, b: &str) -> f64 {
    let (a, b) = (normalize(a), normalize(b));
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    let m = a.chars().count().max(b.chars().count());
    1.0 - levenshtein(&a, &b) as f64 / m as f64
}

/// Dice coefficient over token sets.
pub fn token_dice(a: &str, b: &str) -> f64 {
    let ta: std::collections::BTreeSet<String> = tokens(a).into_iter().collect();
    let tb: std::collections::BTreeSet<String> = tokens(b).into_iter().collect();
    if ta.is_empty() || tb.is_empty() {
        return 0.0;
    }
    let inter = ta.intersection(&tb).count() as f64;
    2.0 * inter / (ta.len() + tb.len()) as f64
}

/// Title similarity: best of Levenshtein ratio, token Dice, and prefix containment
/// (documents often drop subtitles).
pub fn title_similarity(a: &str, b: &str) -> f64 {
    let (na, nb) = (normalize(a), normalize(b));
    if na.is_empty() || nb.is_empty() {
        return 0.0;
    }
    let mut best = lev_ratio(&na, &nb).max(token_dice(&na, &nb));
    let (short, long) = if na.len() <= nb.len() { (&na, &nb) } else { (&nb, &na) };
    if short.split(' ').count() >= 4 && long.starts_with(short.as_str()) {
        best = best.max(0.95);
    }
    best
}

pub fn year_digits(y: &str) -> Option<u32> {
    let d: String = y.chars().filter(|c| c.is_ascii_digit()).collect();
    if d.len() == 4 {
        d.parse().ok()
    } else {
        None
    }
}

pub fn year_suffix(y: &str) -> Option<char> {
    y.chars().last().filter(|c| c.is_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turkish_folding() {
        assert_eq!(normalize("ÇIĞ SÜTTE İŞLEM"), "cig sutte islem");
        assert_eq!(surname_key("Yılmaz"), surname_key("YILMAZ"));
        assert_eq!(surname_key("Öztürk"), "ozturk");
    }

    #[test]
    fn similarity() {
        assert_eq!(levenshtein("kitten", "sitting"), 3);
        assert!(title_similarity("Deep learning for food safety", "Deep Learning for Food Safety.") > 0.99);
        assert!(title_similarity("Deep learning for food safety", "Cheese ripening in caves") < 0.5);
        assert!(title_similarity("Heat effects on milk proteins", "Heat effects on milk proteins: a review of methods") >= 0.95);
    }
}
