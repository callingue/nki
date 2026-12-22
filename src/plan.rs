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

    if let Some((&start, _)) = pending.first_key_value() {
        let path = cycle_path(pipeline, &pending, start);
        return Err(format!("dependency cycle: {}", path.join(" -> ")));
    }

    Ok(order)
}

fn cycle_path<'a>(
    pipeline: &'a Pipeline,
    pending: &BTreeMap<&str, usize>,
    mut name: &'a str,
) -> Vec<&'a str> {
    let mut path = Vec::new();
    let mut positions = BTreeMap::new();

    loop {
        if let Some(&start) = positions.get(name) {
            path.push(name);
            return path[start..].to_vec();
        }

        positions.insert(name, path.len());
        path.push(name);

        name = pipeline.jobs[name]
            .needs
            .iter()
            .map(String::as_str)
            .find(|dependency| pending.contains_key(dependency))
            .expect("pending job has an unresolved dependency");
    }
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

    #[test]
    fn reports_only_the_closed_cycle() {
        let pipeline =
            parse("jobs: {build: {needs: [test]}, test: {needs: [lint]}, lint: {needs: [test]}}")
                .unwrap();

        let error = ordered_jobs(&pipeline).unwrap_err();
        assert_eq!(error, "dependency cycle: test -> lint -> test");
    }

    #[test]
    fn reports_a_job_that_needs_itself() {
        let pipeline = parse("jobs: {test: {needs: [test]}}").unwrap();

        assert_eq!(
            ordered_jobs(&pipeline).unwrap_err(),
            "dependency cycle: test -> test"
        );
    }
}
