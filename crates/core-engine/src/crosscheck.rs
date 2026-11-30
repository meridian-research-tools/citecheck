//! Offline cross-check: in-text citations <-> reference list, duplicates.

use crate::model::MissingCitation;
use crate::text::*;
use citecheck_parser::{Citation, CitationKind, ParsedDocument, Reference};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default)]
pub struct CrossCheck {
    /// per reference: indices into `citations`
    pub cited_by: Vec<Vec<usize>>,
    pub missing: Vec<MissingCitation>,
    pub uncited: Vec<usize>,
    pub duplicates: Vec<Vec<usize>>,
    /// refs that have an author-match but a different year in text
    pub year_conflicts: Vec<(usize, String)>,
}

fn ref_first_key(r: &Reference) -> Option<String> {
    r.authors.first().map(|a| surname_key(a)).filter(|k| !k.is_empty())
}

fn year_compatible(cit: &str, refy: &str) -> bool {
    match (year_digits(cit), year_digits(refy)) {
        (Some(a), Some(b)) if a == b => match (year_suffix(cit), year_suffix(refy)) {
            (Some(x), Some(y)) => x == y,
            _ => true,
        },
        _ => false,
    }
}

fn cit_keys(c: &Citation) -> BTreeSet<String> {
    c.authors.iter().flat_map(|a| tokens(a)).collect()
}

pub fn cross_check(doc: &ParsedDocument) -> CrossCheck {
    let refs = &doc.references;
    let cits = &doc.citations;
    let mut cc = CrossCheck { cited_by: vec![vec![]; refs.len()], ..Default::default() };

    // Effective numbering: if no reference carries a label but numeric citations exist,
    // list order defines the numbers.
    let any_labeled = refs.iter().any(|r| r.number.is_some());
    let numbers: Vec<Option<u32>> = refs
        .iter()
        .enumerate()
        .map(|(i, r)| r.number.or(if any_labeled { None } else { Some(i as u32 + 1) }))
        .collect();
    let by_number: BTreeMap<u32, usize> = numbers
        .iter()
        .enumerate()
        .filter_map(|(i, n)| n.map(|n| (n, i)))
        .collect();

    for (ci, c) in cits.iter().enumerate() {
        match c.kind {
            CitationKind::Numeric => {
                for n in &c.numbers {
                    match by_number.get(n) {
                        Some(&ri) => {
                            if !cc.cited_by[ri].contains(&ci) {
                                cc.cited_by[ri].push(ci);
                            }
                        }
                        None => cc.missing.push(MissingCitation {
                            raw: if c.numbers.len() > 1 { format!("{} → [{}]", c.raw, n) } else { c.raw.clone() },
                            context: c.context.clone(),
                            hint: Some(format!("no_entry_number:{}:{}", n, refs.len())),
                            related_reference: None,
                        }),
                    }
                }
            }
            CitationKind::AuthorYear => {
                let keys = cit_keys(c);
                let cy = c.year.clone().unwrap_or_default();
                let author_matches: Vec<usize> = refs
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| ref_first_key(r).map(|k| keys.contains(&k)).unwrap_or(false))
                    .map(|(i, _)| i)
                    .collect();
                let full: Vec<usize> = author_matches
                    .iter()
                    .copied()
                    .filter(|&i| refs[i].year.as_deref().map(|y| year_compatible(&cy, y)).unwrap_or(false))
                    .collect();
                if !full.is_empty() {
                    for ri in full {
                        if !cc.cited_by[ri].contains(&ci) {
                            cc.cited_by[ri].push(ci);
                        }
                    }
                } else if let Some(&ri) = author_matches.first() {
                    let ry = refs[ri].year.clone().unwrap_or_else(|| "n.d.".into());
                    cc.year_conflicts.push((ri, format!("{} vs {}", cy, ry)));
                    cc.missing.push(MissingCitation {
                        raw: c.raw.clone(),
                        context: c.context.clone(),
                        hint: Some(format!("year_differs:{}:{}", cy, ry)),
                        related_reference: Some(ri),
                    });
                } else {
                    cc.missing.push(MissingCitation {
                        raw: c.raw.clone(),
                        context: c.context.clone(),
                        hint: None,
                        related_reference: None,
                    });
                }
            }
        }
    }
    // Dedupe identical missing entries (same raw + context)
    let mut seen = BTreeSet::new();
    cc.missing.retain(|m| seen.insert((m.raw.clone(), m.context.clone())));

    if !cits.is_empty() {
        for (i, v) in cc.cited_by.iter().enumerate() {
            if v.is_empty() {
                cc.uncited.push(i);
            }
        }
    }
    cc.duplicates = find_duplicates(refs);
    cc
}

pub fn find_duplicates(refs: &[Reference]) -> Vec<Vec<usize>> {
    let n = refs.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn find(p: &mut Vec<usize>, x: usize) -> usize {
        let mut r = x;
        while p[r] != r {
            r = p[r];
        }
        let mut c = x;
        while p[c] != r {
            let nx = p[c];
            p[c] = r;
            c = nx;
        }
        r
    }
    let titles: Vec<String> = refs.iter().map(|r| r.title.as_deref().map(normalize).unwrap_or_default()).collect();
    let raws: Vec<String> = refs.iter().map(|r| normalize(&r.raw)).collect();
    let mut by_doi: BTreeMap<&str, usize> = BTreeMap::new();
    for (i, r) in refs.iter().enumerate() {
        if let Some(d) = r.doi.as_deref() {
            if let Some(&j) = by_doi.get(d) {
                let (a, b) = (find(&mut parent, i), find(&mut parent, j));
                parent[a] = b;
            } else {
                by_doi.insert(d, i);
            }
        }
    }
    let mut buckets: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, r) in refs.iter().enumerate() {
        buckets.entry(ref_first_key(r).unwrap_or_default()).or_default().push(i);
    }
    for idxs in buckets.values() {
        for (a, &i) in idxs.iter().enumerate() {
            for &j in &idxs[a + 1..] {
                let same_year = match (&refs[i].year, &refs[j].year) {
                    (Some(x), Some(y)) => year_digits(x) == year_digits(y),
                    _ => true,
                };
                if !same_year {
                    continue;
                }
                let dup = if raws[i] == raws[j] {
                    true
                } else if !titles[i].is_empty() && !titles[j].is_empty() {
                    lev_ratio(&titles[i], &titles[j]) >= 0.92
                } else {
                    false
                };
                // Different DOIs on both sides => distinct works (e.g. part 1 / part 2)
                let conflicting_doi = matches!((&refs[i].doi, &refs[j].doi), (Some(x), Some(y)) if x != y);
                if dup && !conflicting_doi {
                    let (ra, rb) = (find(&mut parent, i), find(&mut parent, j));
                    parent[ra] = rb;
                }
            }
        }
    }
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..n {
        let r = find(&mut parent, i);
        groups.entry(r).or_default().push(i);
    }
    let mut out: Vec<Vec<usize>> = groups.into_values().filter(|g| g.len() > 1).collect();
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use citecheck_parser::*;

    #[test]
    fn apa_missing_uncited_year_conflict() {
        let md = "Text (Smith & Jones, 2020), (Brown, 2017) and (Ghost, 2015). Also Lee (2019).\n\n## References\n\nSmith, J., & Jones, B. (2020). Deep learning for food safety. J Food Sci, 85(3), 1-2.\nBrown, T. (2018). Cheese ripening. Dairy J, 5, 1-9.\nLee, C. (2019). Rapid milk tests. Milk J, 2, 3-4.\nUnused, A. (2010). Never cited work. Old J, 1, 1-2.\n";
        let d = parse_markdown(md);
        let cc = cross_check(&d);
        assert_eq!(d.references.len(), 4);
        let raws: Vec<_> = cc.missing.iter().map(|m| m.raw.clone()).collect();
        assert!(raws.iter().any(|r| r.contains("Ghost")), "{raws:?}");
        let brown = cc.missing.iter().find(|m| m.raw.contains("Brown")).unwrap();
        assert_eq!(brown.hint.as_deref(), Some("year_differs:2017:2018"));
        assert_eq!(brown.related_reference, Some(1));
        // Brown ref is uncited (year differs) and Unused too
        assert_eq!(cc.uncited, vec![1, 3]);
        assert_eq!(cc.cited_by[0].len(), 1);
        assert_eq!(cc.cited_by[2].len(), 1);
    }

    #[test]
    fn numeric_missing_and_uncited() {
        let md = "A [1], B [2,5].\n\n## References\n\n1. A. Kaya, \"Title one,\" J. A, 2020.\n2. B. Demir, \"Title two,\" J. B, 2019.\n3. C. Lee, \"Title three,\" J. C, 2018.\n";
        let d = parse_markdown(md);
        let cc = cross_check(&d);
        assert_eq!(cc.missing.len(), 1);
        assert!(cc.missing[0].hint.as_deref().unwrap().starts_with("no_entry_number:5"));
        assert_eq!(cc.uncited, vec![2]);
    }

    #[test]
    fn duplicates_found() {
        let md = "x\n\n## References\n\nSmith, J. (2020). Deep learning for food safety. J Food Sci, 85, 1-2. https://doi.org/10.1/abc\nSmith, J. (2020). Deep Learning for Food Safety. Journal of Food Science, 85, 1-2.\nSmith, J. (2020). Different thing entirely. Other, 1, 1-2.\n";
        let d = parse_markdown(md);
        let cc = cross_check(&d);
        assert_eq!(cc.duplicates, vec![vec![0, 1]]);
    }

    #[test]
    fn turkish_surnames_match_case_insensitive() {
        let md = "Metin (ÖZTÜRK, 2021).\n\n## Kaynakça\n\nÖztürk, Ğ. (2021). Çiğ sütte mikrobiyal yük. Türk Dergisi, 3(1), 1-10.\n";
        let d = parse_markdown(md);
        let cc = cross_check(&d);
        assert!(cc.missing.is_empty(), "{:?}", cc.missing);
        assert!(cc.uncited.is_empty());
    }
}
