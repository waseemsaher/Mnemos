//! Bounded ephemeral reranking. No embeddings, indexes or summaries survive a call.
use crate::{Failure, ProviderResult, Ranking};
use anyhow::{Result, ensure};
use mnemos_core::{Vault, looks_sensitive};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;

const POOL_SIZE: usize = 16;

#[derive(Serialize, Deserialize, PartialEq)]
struct Hit {
    id: i64,
    project: i64,
    conversation: i64,
    title: String,
    source: String,
    timestamp: Option<i64>,
    excerpt: String,
    sensitive: bool,
    #[serde(default)]
    lexical_rank: Option<usize>,
}

#[derive(Serialize, PartialEq)]
pub(crate) struct Pool(Vec<Hit>);

fn search(vault: &mut Vault, project: i64, query: Option<&str>) -> Result<Vec<Hit>> {
    let mut hits: Vec<Hit> = serde_json::from_value(vault.execute_as("local-ai",json!({
        "op":"search", "project":project, "query":query, "shareable_only":true, "limit":POOL_SIZE
    }))?)?;
    hits.retain(|hit| {
        hit.project == project
            && !hit.sensitive
            && !hit.excerpt.trim().is_empty()
            && !looks_sensitive(&hit.excerpt)
            && !looks_sensitive(&hit.title)
            && !looks_sensitive(&hit.source)
    });
    Ok(hits)
}

impl Pool {
    pub(crate) fn retrieve(vault: &mut Vault, project: i64, query: &str) -> Result<Self> {
        let mut lexical = search(vault, project, Some(query))?;
        let mut recent = search(vault, project, None)?;
        for (position, hit) in lexical.iter_mut().enumerate() {
            hit.lexical_rank = Some(position + 1);
            if let Some(same) = recent.iter_mut().find(|r| r.id == hit.id) {
                same.lexical_rank = hit.lexical_rank;
            }
        }
        // Reserve half the window for keyword hits. Recent text can also match
        // semantically when a query contains none of its original terms.
        let rest = lexical.split_off(lexical.len().min(POOL_SIZE / 2));
        let mut seen = HashSet::new();
        let pool = lexical
            .into_iter()
            .chain(recent)
            .chain(rest)
            .filter(|h| seen.insert(h.id))
            .take(POOL_SIZE)
            .collect::<Vec<_>>();
        ensure!(!pool.is_empty(), "No eligible excerpts in that project");
        Ok(Self(pool))
    }

    pub(crate) fn inputs<'a>(&'a self, query: &'a str) -> Vec<&'a str> {
        std::iter::once(query)
            .chain(self.0.iter().map(|hit| hit.excerpt.as_str()))
            .collect()
    }

    pub(crate) fn references(&self) -> Value {
        Value::Array(
            self.0
                .iter()
                .map(|hit| {
                    json!({
                        "message":hit.id,"conversation":hit.conversation,"title":hit.title,
                        "source":hit.source, "timestamp":hit.timestamp
                    })
                })
                .collect(),
        )
    }

    pub(crate) fn fallback(&self, limit: usize, reason: Failure) -> Value {
        let mut results: Vec<_> = self
            .0
            .iter()
            .filter(|hit| hit.lexical_rank.is_some())
            .collect();
        let method = if results.is_empty() {
            results.extend(self.0.iter());
            "recent"
        } else {
            results.sort_by_key(|hit| hit.lexical_rank);
            "keyword"
        };
        results.truncate(limit);
        json!({"status":"fallback", "method":method, "reason":reason, "results":results})
    }

    pub(crate) fn rank(
        &self,
        vectors: Vec<Vec<f32>>,
        ranking: Ranking,
        limit: usize,
    ) -> ProviderResult<Value> {
        let (query, rest) = vectors.split_first().ok_or(Failure::InvalidReply)?;
        if rest.len() != self.0.len() {
            return Err(Failure::InvalidReply);
        }
        let mut hits = self
            .0
            .iter()
            .zip(rest)
            .map(|(hit, v)| cosine(query, v).map(|similarity| (hit, similarity, similarity)))
            .collect::<ProviderResult<Vec<_>>>()?;
        hits.sort_by(|a, b| b.1.total_cmp(&a.1));
        if ranking == Ranking::Hybrid {
            // Reciprocal rank fusion. Absent keyword matches contribute nothing.
            let reciprocal = |rank: usize| 1.0 / (60.0 + rank as f64);
            for (position, (hit, _, score)) in hits.iter_mut().enumerate() {
                *score = reciprocal(position + 1) + hit.lexical_rank.map_or(0.0, reciprocal);
            }
            hits.sort_by(|a, b| b.2.total_cmp(&a.2));
        }
        Ok(Value::Array(
            hits.into_iter()
                .take(limit)
                .map(|(hit, similarity, score)| {
                    let mut result = json!(hit);
                    result["similarity"] = json!(similarity);
                    result["score"] = json!(score);
                    result
                })
                .collect(),
        ))
    }
}

fn cosine(a: &[f32], b: &[f32]) -> ProviderResult<f64> {
    if a.len() != b.len() || !(1..=8192).contains(&a.len()) {
        return Err(Failure::InvalidReply);
    }
    let (mut aa, mut bb, mut dot) = (0.0, 0.0, 0.0);
    for (&x, &y) in a.iter().zip(b) {
        let x = f64::from(x);
        let y = f64::from(y);
        aa += x * x;
        bb += y * y;
        dot += x * y;
    }
    let similarity = dot / (aa.sqrt() * bb.sqrt());
    if !similarity.is_finite() {
        return Err(Failure::InvalidReply);
    }
    Ok(similarity.clamp(-1.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn similarity_checks_vectors_before_ranking() {
        assert_eq!(cosine(&[2., 0.], &[0., 1.]), Ok(0.));
        assert_eq!(cosine(&[1.], &[-1.]), Ok(-1.));
        for invalid in [&[][..], &[0.], &[f32::NAN], &[f32::INFINITY], &[0., 1.]] {
            assert_eq!(cosine(&[1.], invalid), Err(Failure::InvalidReply));
        }
        assert_eq!(cosine(&[0.; 8193], &[1.; 8193]), Err(Failure::InvalidReply));
    }
}
