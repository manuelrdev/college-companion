//! The class knowledge graph as a prerequisite DAG: ideas (propositions) point
//! to the ideas they depend on. Writes are rejected when they would create a
//! cycle; reads tolerate cycles that only a sync merge could have produced.
use super::records::{Proposition, StudyStatus};
use crate::error::{AppError, Result};
use serde::Serialize;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use uuid::Uuid;

/// Prerequisite edges keyed by idea, keeping only edges to ideas that exist.
pub fn edges(ideas: &[Proposition]) -> HashMap<Uuid, Vec<Uuid>> {
    let known: HashSet<Uuid> = ideas.iter().map(|p| p.id).collect();
    ideas
        .iter()
        .map(|p| {
            (
                p.id,
                p.prerequisites
                    .iter()
                    .copied()
                    .filter(|q| known.contains(q) && *q != p.id)
                    .collect(),
            )
        })
        .collect()
}

/// Depth-first search for a cycle. Returns one idea on a cycle, if any.
pub fn find_cycle(graph: &HashMap<Uuid, Vec<Uuid>>) -> Option<Uuid> {
    #[derive(Clone, Copy, PartialEq)]
    enum Mark {
        Active,
        Done,
    }
    let mut marks: HashMap<Uuid, Mark> = HashMap::new();
    let mut roots: Vec<Uuid> = graph.keys().copied().collect();
    roots.sort();
    for root in roots {
        if marks.contains_key(&root) {
            continue;
        }
        // Iterative DFS: (node, index of the next prerequisite to visit).
        let mut stack = vec![(root, 0usize)];
        marks.insert(root, Mark::Active);
        while let Some((node, index)) = stack.last_mut() {
            let next = graph.get(node).and_then(|p| p.get(*index)).copied();
            *index += 1;
            match next {
                Some(child) => match marks.get(&child) {
                    Some(Mark::Active) => return Some(child),
                    Some(Mark::Done) => {}
                    None => {
                        marks.insert(child, Mark::Active);
                        stack.push((child, 0));
                    }
                },
                None => {
                    marks.insert(*node, Mark::Done);
                    stack.pop();
                }
            }
        }
    }
    None
}

/// Validates new prerequisites for `id` against the whole class graph.
pub fn check_prerequisites(ideas: &[Proposition], id: Uuid, prerequisites: &[Uuid]) -> Result<()> {
    let known: HashSet<Uuid> = ideas.iter().map(|p| p.id).collect();
    if !known.contains(&id) {
        return Err(AppError::new("unknown_idea", "This idea is unavailable."));
    }
    let unique: HashSet<&Uuid> = prerequisites.iter().collect();
    if prerequisites.len() > super::records::MAX_PREREQUISITES
        || unique.len() != prerequisites.len()
    {
        return Err(AppError::new(
            "validation",
            "Choose at most 32 different prerequisite ideas.",
        ));
    }
    if prerequisites.contains(&id) {
        return Err(AppError::new(
            "graph_cycle",
            "An idea cannot be its own prerequisite.",
        ));
    }
    if prerequisites.iter().any(|p| !known.contains(p)) {
        return Err(AppError::new(
            "unknown_idea",
            "A prerequisite idea is unavailable. Reload the graph.",
        ));
    }
    let mut graph = edges(ideas);
    graph.insert(id, prerequisites.to_vec());
    if find_cycle(&graph).is_some() {
        return Err(AppError::new(
            "graph_cycle",
            "That prerequisite would create a loop: one of those ideas already depends on this one. Nothing was saved.",
        ));
    }
    Ok(())
}

/// Ideas ordered so every prerequisite comes before the ideas that need it
/// (Kahn's algorithm, ties broken by title). Ideas caught in a cycle, which
/// only an unreviewed sync merge can create, follow in title order.
pub fn topological_order(ideas: &[Proposition]) -> Vec<Uuid> {
    let graph = edges(ideas);
    let titles: HashMap<Uuid, (&str, Uuid)> = ideas
        .iter()
        .map(|p| (p.id, (p.title.as_str(), p.id)))
        .collect();
    let mut indegree: HashMap<Uuid, usize> = graph.iter().map(|(k, v)| (*k, v.len())).collect();
    let mut dependents: HashMap<Uuid, Vec<Uuid>> = HashMap::new();
    for (node, prerequisites) in &graph {
        for p in prerequisites {
            dependents.entry(*p).or_default().push(*node);
        }
    }
    let mut ready: BTreeSet<(&str, Uuid)> = indegree
        .iter()
        .filter(|(_, d)| **d == 0)
        .map(|(id, _)| titles[id])
        .collect();
    let mut order = Vec::with_capacity(ideas.len());
    while let Some(first) = ready.pop_first() {
        let id = first.1;
        order.push(id);
        for next in dependents.get(&id).into_iter().flatten() {
            let d = indegree.get_mut(next).unwrap();
            *d -= 1;
            if *d == 0 {
                ready.insert(titles[next]);
            }
        }
    }
    if order.len() < ideas.len() {
        let placed: HashSet<Uuid> = order.iter().copied().collect();
        let mut rest: Vec<(&str, Uuid)> = ideas
            .iter()
            .filter(|p| !placed.contains(&p.id))
            .map(|p| titles[&p.id])
            .collect();
        rest.sort();
        order.extend(rest.into_iter().map(|(_, id)| id));
    }
    order
}

/// Layer of each idea: 0 for ideas without prerequisites, otherwise one more
/// than its deepest prerequisite.
pub fn depths(ideas: &[Proposition]) -> HashMap<Uuid, usize> {
    let graph = edges(ideas);
    let mut depth: HashMap<Uuid, usize> = HashMap::new();
    for id in topological_order(ideas) {
        let d = graph[&id]
            .iter()
            .filter_map(|p| depth.get(p))
            .map(|d| d + 1)
            .max()
            .unwrap_or(0);
        depth.insert(id, d);
    }
    depth
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Neighborhood {
    /// Prerequisite ancestors of the targets, in topological order.
    pub prerequisites: Vec<Uuid>,
    /// Ideas that build on the targets, in topological order.
    pub dependents: Vec<Uuid>,
}

/// Prerequisite ancestors and downstream dependents of `targets`, up to
/// `max_depth` edges away (breadth-first, so the nearest ideas come first).
pub fn neighborhood(ideas: &[Proposition], targets: &[Uuid], max_depth: usize) -> Neighborhood {
    let graph = edges(ideas);
    let mut reverse: HashMap<Uuid, Vec<Uuid>> = HashMap::new();
    for (node, prerequisites) in &graph {
        for p in prerequisites {
            reverse.entry(*p).or_default().push(*node);
        }
    }
    let walk = |adjacent: &HashMap<Uuid, Vec<Uuid>>| -> HashSet<Uuid> {
        let mut seen: HashSet<Uuid> = targets.iter().copied().collect();
        let mut found = HashSet::new();
        let mut queue: VecDeque<(Uuid, usize)> = targets.iter().map(|t| (*t, 0)).collect();
        while let Some((node, d)) = queue.pop_front() {
            if d >= max_depth {
                continue;
            }
            for next in adjacent.get(&node).into_iter().flatten() {
                if seen.insert(*next) {
                    found.insert(*next);
                    queue.push_back((*next, d + 1));
                }
            }
        }
        found
    };
    let up = walk(&graph);
    let down = walk(&reverse);
    let order = topological_order(ideas);
    Neighborhood {
        prerequisites: order.iter().copied().filter(|id| up.contains(id)).collect(),
        dependents: order
            .iter()
            .copied()
            .filter(|id| down.contains(id))
            .collect(),
    }
}

/// Ideas whose citations point at sources filed under `chapter`.
pub fn chapter_ideas(status: &StudyStatus, chapter: Uuid) -> Vec<Uuid> {
    let sources: HashSet<Uuid> = status
        .materials
        .iter()
        .filter(|m| m.chapter_id == Some(chapter))
        .map(|m| m.id)
        .collect();
    status
        .propositions
        .iter()
        .filter(|p| {
            p.citations
                .iter()
                .any(|c| c.source_id.is_some_and(|s| sources.contains(&s)))
        })
        .map(|p| p.id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    pub(crate) fn idea(title: &str, prerequisites: &[Uuid]) -> Proposition {
        let mut value: Proposition = serde_json::from_value(serde_json::json!({
            "schemaVersion":1,"id":Uuid::new_v4(),"revisionId":Uuid::new_v4(),"parentRevisionIds":[],
            "writerDeviceId":Uuid::new_v4(),"createdAt":"2026-12-01T00:00:00Z","updatedAt":"2026-12-01T00:00:00Z",
            "title":title,"body":"Body","citations":[]})).unwrap();
        value.prerequisites = prerequisites.to_vec();
        value
    }
    fn chain() -> Vec<Proposition> {
        // velocity -> momentum -> impulse -> collisions, and mass -> momentum.
        let velocity = idea("Velocity", &[]);
        let mass = idea("Mass", &[]);
        let momentum = idea("Momentum", &[velocity.id, mass.id]);
        let impulse = idea("Impulse", &[momentum.id]);
        let collisions = idea("Collisions", &[impulse.id]);
        vec![collisions, impulse, momentum, mass, velocity]
    }
    #[test]
    fn rejects_edges_that_would_create_a_cycle() {
        let ideas = chain();
        let (collisions, momentum, velocity) = (ideas[0].id, ideas[2].id, ideas[4].id);
        // Velocity needing Collisions closes velocity -> ... -> collisions.
        let error = check_prerequisites(&ideas, velocity, &[collisions]).unwrap_err();
        assert_eq!(error.code, "graph_cycle");
        assert_eq!(
            check_prerequisites(&ideas, momentum, &[momentum])
                .unwrap_err()
                .code,
            "graph_cycle"
        );
        assert_eq!(
            check_prerequisites(&ideas, momentum, &[Uuid::new_v4()])
                .unwrap_err()
                .code,
            "unknown_idea"
        );
        assert_eq!(
            check_prerequisites(&ideas, momentum, &[velocity, velocity])
                .unwrap_err()
                .code,
            "validation"
        );
        // A new, acyclic edge is fine.
        check_prerequisites(&ideas, collisions, &[ideas[1].id, velocity]).unwrap();
        assert!(find_cycle(&edges(&ideas)).is_none());
    }
    #[test]
    fn orders_prerequisites_first_and_finds_the_neighborhood() {
        let ideas = chain();
        let order = topological_order(&ideas);
        let position = |id: Uuid| order.iter().position(|x| *x == id).unwrap();
        for idea in &ideas {
            for p in &idea.prerequisites {
                assert!(
                    position(*p) < position(idea.id),
                    "{} before {}",
                    p,
                    idea.title
                );
            }
        }
        let depth = depths(&ideas);
        assert_eq!(depth[&ideas[4].id], 0);
        assert_eq!(depth[&ideas[2].id], 1);
        assert_eq!(depth[&ideas[0].id], 3);
        let around = neighborhood(&ideas, &[ideas[1].id], 8);
        assert_eq!(around.prerequisites.len(), 3);
        assert_eq!(*around.prerequisites.last().unwrap(), ideas[2].id);
        assert_eq!(around.dependents, vec![ideas[0].id]);
        let near = neighborhood(&ideas, &[ideas[1].id], 1);
        assert_eq!(near.prerequisites, vec![ideas[2].id]);
    }
    #[test]
    fn tolerates_cycles_and_dangling_edges_from_sync() {
        let mut ideas = chain();
        let first = ideas[4].id;
        ideas[4].prerequisites = vec![ideas[0].id, Uuid::new_v4()];
        assert!(find_cycle(&edges(&ideas)).is_some());
        let order = topological_order(&ideas);
        assert_eq!(order.len(), ideas.len());
        assert!(order.contains(&first));
        assert_eq!(depths(&ideas).len(), ideas.len());
    }
}
