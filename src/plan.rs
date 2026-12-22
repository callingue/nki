use crate::config::Pipeline;
use std::collections::{BTreeMap, BTreeSet};

fn validate_dependencies(pipeline: &Pipeline) -> Result<(), String> {
    for (name, job) in &pipeline.jobs {
        for dependency in &job.needs {
            if !pipeline.jobs.contains_key(dependency) {
                return Err(format!("job '{name}' needs unknown job '{dependency}'"));
            }
        }
    }

    Ok(())
}

pub fn ordered_jobs(pipeline: &Pipeline) -> Result<Vec<&str>, String> {
    validate_dependencies(pipeline)?;

    let mut pending = BTreeMap::new();
    let mut dependents: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut ready = BTreeSet::new();

    for (name, job) in &pipeline.jobs {
        let name = name.as_str();
        pending.insert(name, job.needs.len());

        if job.needs.is_empty() {
            ready.insert(name);
        }

        for dependency in &job.needs {
            dependents
                .entry(dependency.as_str())
                .or_default()
                .push(name);
        }
    }

    let mut order = Vec::with_capacity(pending.len());

    while let Some(name) = ready.pop_first() {
        pending.remove(name);
        order.push(name);

        if let Some(waiting) = dependents.get(name) {
            for &dependent in waiting {
                let remaining = pending.get_mut(dependent).expect("dependent is pending");
                *remaining -= 1;

                if *remaining == 0 {
                    ready.insert(dependent);
                }
            }
        }
    }

    if !pending.is_empty() {
        return Err("dependency cycle detected".to_string());
    }

    Ok(order)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::parse;

    #[test]
    fn rejects_unknown_dependency() {
        let pipeline = parse("jobs: {build: {needs: [test]}}").unwrap();
        let error = validate_dependencies(&pipeline).unwrap_err();

        assert_eq!(error, "job 'build' needs unknown job 'test'");
    }

    #[test]
    fn orders_dependencies_before_their_users() {
        let pipeline = parse("jobs: {build: {needs: [test, lint]}, test: {}, lint: {}}").unwrap();

        assert_eq!(ordered_jobs(&pipeline).unwrap(), ["lint", "test", "build"]);
    }
}
